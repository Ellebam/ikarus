pub use crate::{
    Command, Flag, GOING, OLD, On, app, boardwire, config, doctor, envelope, hex, hosts, ledger,
    lock, names, paths, planets, process, release, state, units, validate,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Unavailable;

impl From<Unavailable> for std::io::ErrorKind {
    fn from(_: Unavailable) -> Self {
        Self::Other
    }
}
