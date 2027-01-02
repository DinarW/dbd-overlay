/* Lets the pages of the overlay's windows work inside stream.html. They ask the app for
   everything there, and here they get the same from the page around them. */
window.__TAURI__ = {
  core: {
    invoke: async (command) => (command === "get_state" ? window.parent.scenes.state() : undefined),
    convertFileSrc: (id, scheme) => `${scheme}/${id}`,
  },
  event: {
    listen: async (_, tell) => window.parent.scenes.listen((payload) => tell({ payload })),
  },
};
