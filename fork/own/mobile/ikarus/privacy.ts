/**
 * The two texts that say what happens with somebody's data. They are a draft until the owner has read them, and that
 * comes before the first upload. Each sentence has to stay true, so change them with the code.
 */
export const firstPairing = {
  title: 'Your chats stay on your computers',
  text: 'This phone shows the chats and files of the computers you pair. The agents there send what you write, and the files they read for it, to the companies that make them, as they do when you sit at the computer. We get none of it.'
}

export const privacy: readonly { title: string; text: string }[] = [
  {
    title: 'We get nothing',
    text: 'The app has no account, no advertising and no counting of what you do. It sends nothing to us and nothing to the makers of Orca.'
  },
  {
    title: 'Your computers',
    text: 'Chats, files and recordings of your voice go between this phone and the computers you paired. We keep no copy. This phone keeps only what stands under "On this phone".'
  },
  {
    title: 'The way between them',
    text: 'The connection is encrypted from the phone to the computer. Ikarus has no relay today. A relay that passes it on would see that and when the two talk and from which internet address, but not what.'
  },
  {
    title: 'The agents',
    text: 'An agent on your computer sends what you write, and the files it reads for it, to the company that makes it, for example Anthropic or OpenAI. That is the same as when you sit at the computer, and their rules apply.'
  },
  {
    title: 'Your board',
    text: 'If you type the address of your board, the app reads the open questions there and sends your answers to that address, and to nobody else.'
  },
  {
    title: 'On this phone',
    text: 'The phone keeps the list of your computers, the keys for them, the address of your board, your settings, a log of connections, what you typed and did not send, and copies of what it showed last, such as lists, parts of chats and pages. Remove a computer in the settings to delete its key and these copies.'
  },
  {
    title: 'A lost phone',
    text: 'Remove the phone on each computer, in the settings under Mobile. It can then no longer connect.'
  },
  {
    title: 'Camera, microphone and pictures',
    text: 'The camera reads the code of a computer and takes pictures you attach. The microphone is for dictation. The phone asks you before the first use of each.'
  },
  {
    title: 'Calls to others',
    text: 'The signs of some agents, projects and web pages come from Google, GitHub or the web page itself. Whoever sends one sees the internet address of this phone, and Google also which project or page it belongs to. The check of your internet under Troubleshooting asks Google too. A picture in a chat that lies on a web page loads from there after you allowed it, and that page sees the internet address of this phone.'
  },
  {
    title: 'Notices and crashes',
    text: 'The app does not send notices yet. A report about a crash stays on this phone. Apple gives us reports only if you allowed that in the settings of the phone. If you test the app in TestFlight, your feedback, your screenshots and reports about crashes reach us through Apple.'
  },
  {
    title: 'Questions',
    text: 'Write to us at github.com/Ellebam/ikarus/issues. Everybody can read what stands there.'
  }
]
