/** Shared settings state for a `group` of <local-ai-settings>/<local-ai-chat>
 * elements: persisted to localStorage, broadcast live via a `window` custom
 * event so multiple elements on one page stay in sync -- e.g. one settings
 * panel driving two separate chat instances -- without a heavier pub/sub
 * abstraction. */

const EVENT_NAME = "local-ai-chat:settings-change";
const STORAGE_PREFIX = "local-ai-chat:";

function storageKey(group) {
  return `${STORAGE_PREFIX}${group}`;
}

export function loadSettings(group) {
  try {
    const raw = localStorage.getItem(storageKey(group));
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

export function saveSettings(group, settings) {
  try {
    localStorage.setItem(storageKey(group), JSON.stringify(settings));
  } catch {
    // localStorage unavailable (private browsing, quota, etc.) -- settings
    // just won't persist across reloads; the broadcast below still reaches
    // elements already on the page.
  }
  window.dispatchEvent(new CustomEvent(EVENT_NAME, { detail: { group, settings } }));
}

/** Returns an unsubscribe function. */
export function subscribeSettings(group, callback) {
  const handler = (event) => {
    if (event.detail.group === group) callback(event.detail.settings);
  };
  window.addEventListener(EVENT_NAME, handler);
  return () => window.removeEventListener(EVENT_NAME, handler);
}
