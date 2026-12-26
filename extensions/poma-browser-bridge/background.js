// Poma Browser Bridge — MV3 Service Worker
// Solo ejecuta acciones explícitamente aprobadas por el usuario en Poma Guardian.
chrome.runtime.onInstalled.addListener(() => {
  console.log("Poma Browser Bridge v0.5.0 listo.");
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.type === "SAVE_PAIRING") {
    chrome.storage.local.set({ pomaToken: msg.token || "", pomaPort: msg.port || 17391 }, () => {
      sendResponse({ ok: true });
    });
    return true;
  }
  if (msg?.type === "GET_STATUS") {
    chrome.storage.local.get(["pomaToken", "pomaPort"], (data) => {
      sendResponse({ paired: Boolean(data.pomaToken), port: data.pomaPort || 17391 });
    });
    return true;
  }
  return false;
});
