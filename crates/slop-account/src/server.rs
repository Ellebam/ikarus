//! Sockets, connections and the one thread that owns the store.

use crate::{Result, store::Store};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    HeaderMap, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{HeaderName, HeaderValue},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    fs,
    io::ErrorKind,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::Path,
    sync::{Arc, mpsc},
    time::Duration,
};
use tokio::{
    net::UnixListener,
    sync::{Semaphore, oneshot},
    time::timeout,
};

pub type Reply = Response<Full<Bytes>>;
const SLOWEST: Duration = Duration::from_secs(10);
const BODY: usize = 16 * 1024;
const RETRY_SECONDS: &str = "5";

type Job = Box<dyn FnOnce(&mut Store) + Send>;

/// Hands work to the thread of the store. Each side has places of its own, so a crowd on the open
/// side leaves the private page its turn.
pub struct Desk {
    jobs: mpsc::Sender<Job>,
    places: Arc<Semaphore>,
}

impl Desk {
    pub fn open(mut store: Store, places: usize) -> Self {
        let (jobs, work) = mpsc::channel::<Job>();
        std::thread::spawn(move || {
            for job in work {
                job(&mut store);
            }
        });
        Self {
            jobs,
            places: Arc::new(Semaphore::new(places)),
        }
    }

    /// The same store with other places.
    pub fn beside(&self, places: usize) -> Self {
        Self {
            jobs: self.jobs.clone(),
            places: Arc::new(Semaphore::new(places)),
        }
    }

    /// An error means that nobody could look, so the caller refuses.
    pub async fn ask<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (answer, wait) = oneshot::channel();
        let place = self.places.clone().try_acquire_owned()?;
        let job: Job = Box::new(move |store| {
            // Nothing is done for a caller who left.
            let done = (!answer.is_closed()).then(|| work(store));
            drop(place);
            if let Some(done) = done {
                drop(answer.send(done));
            }
        });
        self.jobs.send(job).map_err(|_| "the store is gone")?;
        wait.await?
    }
}

pub fn reply(status: StatusCode, kind: &'static str, body: impl Into<Bytes>) -> Reply {
    let mut reply = Response::new(Full::new(body.into()));
    *reply.status_mut() = status;
    for (name, value) in [
        ("content-type", kind),
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
    ] {
        reply.headers_mut().insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    reply
}

pub fn json(status: StatusCode, body: &Value) -> Reply {
    reply(status, "application/json", body.to_string())
}

pub fn refuse(status: StatusCode, error: &str) -> Reply {
    let mut reply = json(status, &json!({ "error": error }));
    if matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
    ) {
        reply
            .headers_mut()
            .insert("retry-after", HeaderValue::from_static(RETRY_SECONDS));
    }
    reply
}

/// A header that must not stand there twice.
pub fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

pub async fn body(request: Request<Incoming>) -> Option<Bytes> {
    let body = timeout(SLOWEST, Limited::new(request.into_body(), BODY).collect()).await;
    Some(body.ok()?.ok()?.to_bytes())
}

/// Binds a socket in a folder of its own. Who may open the folder may speak to this side.
pub fn listen(folder: &Path) -> Result<UnixListener> {
    let say = |text: &str| format!("{}: {text}", folder.display());
    let about = fs::symlink_metadata(folder).map_err(|e| say(&e.to_string()))?;
    if !about.is_dir() || about.uid() != rustix::process::geteuid().as_raw() {
        return Err(say("must be a folder of the user of this service").into());
    }
    if about.mode() & 0o027 != 0 {
        return Err(
            say("only its group may open it, and nobody else may write (mode 0750)").into(),
        );
    }
    let path = folder.join("socket");
    match fs::symlink_metadata(&path) {
        Ok(old) if old.file_type().is_socket() => {
            match std::os::unix::net::UnixStream::connect(&path) {
                Err(e) if e.kind() == ErrorKind::ConnectionRefused => fs::remove_file(&path)?,
                _ => return Err(say("another service answers here").into()),
            }
        }
        Ok(_) => return Err(say("holds another file named socket").into()),
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(say(&e.to_string()).into()),
    }
    let listener = UnixListener::bind(&path).map_err(|e| say(&e.to_string()))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o660))?;
    Ok(listener)
}

/// Serves one side for ever, with at most `most` connections at a time.
pub async fn serve<F, Fut>(listener: UnixListener, most: usize, handler: F)
where
    F: Fn(Request<Incoming>) -> Fut + Clone + Send + 'static,
    Fut: Future<Output = Reply> + Send + 'static,
{
    let places = Arc::new(Semaphore::new(most));
    loop {
        let Ok(place) = places.clone().acquire_owned().await else {
            return;
        };
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                println!("accept {}", error.kind());
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let handler = handler.clone();
        tokio::spawn(async move {
            let service = service_fn(move |request| {
                let reply = handler(request);
                async move { Ok::<_, Infallible>(reply.await) }
            });
            let _ = http1::Builder::new()
                // One call for each connection, so nobody keeps a place by calling again.
                .keep_alive(false)
                .timer(TokioTimer::new())
                .header_read_timeout(SLOWEST)
                .max_buf_size(BODY)
                .serve_connection(TokioIo::new(stream), service)
                .await;
            drop(place);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[tokio::test]
    async fn one_side_cannot_take_the_places_of_the_other() {
        let home = tempfile::tempdir().unwrap();
        let open = Desk::open(Store::open(&home.path().join("db")).unwrap(), 2);
        let private = open.beside(1);
        let (go, wait) = mpsc::channel::<()>();
        let busy = open.ask(move |_| Ok(wait.recv()?));
        let ran = Arc::new(AtomicBool::new(false));
        let seen = ran.clone();
        let gone = open.ask(move |_| {
            seen.store(true, Ordering::SeqCst);
            Ok(())
        });
        let (mut busy, mut gone) = (Box::pin(busy), Box::pin(gone));
        let short = Duration::from_millis(50);
        assert!(timeout(short, &mut busy).await.is_err());
        assert!(timeout(short, &mut gone).await.is_err());
        assert!(open.ask(|_| Ok(())).await.is_err(), "no third place");
        drop(gone);
        assert!(
            open.ask(|_| Ok(())).await.is_err(),
            "who left still has the place until the store got there"
        );
        let mut page = Box::pin(private.ask(|_| Ok(7)));
        assert!(timeout(short, &mut page).await.is_err());
        go.send(()).unwrap();
        busy.await.unwrap();
        assert_eq!(page.await.unwrap(), 7);
        assert!(!ran.load(Ordering::SeqCst), "nobody waits for it any more");
        open.ask(|_| Ok(())).await.unwrap();
    }
}
