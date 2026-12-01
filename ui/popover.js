// Tray popover. Toggles keep it open (several in a row); pauses, "Rules…",
// "Quit", Esc and clicking outside close it (decided in Rust).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

let state = null;
let S = {};
const $ = (id) => document.getElementById(id);

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  for (const child of children) node.append(child);
  return node;
}

function act(action, extra = {}) {
  return invoke("popover_action", { action: { action, ...extra } });
}

function fit() {
  const height = Math.ceil(document.getElementById("pop").getBoundingClientRect().height);
  invoke("popover_resize", { height });
}

function render() {
  const v = state.view;
  document.documentElement.lang = S.lang;
  for (const node of document.querySelectorAll("[data-s]")) node.textContent = S[node.dataset.s] ?? "";
  $("summary").textContent = v.summary;
  $("status-dot").className = `dot${v.tray === "holding" ? " on" : ""}`;
  $("enabled").checked = v.config.enabled;
  $("autostart").checked = state.autostart;
  $("resume").hidden = !v.paused;
  for (const b of document.querySelectorAll(".pop-pause [data-action]")) b.disabled = !v.config.enabled;

  const list = $("pop-rules");
  const focusedId = document.activeElement?.dataset?.id;
  list.replaceChildren();
  $("pop-empty").hidden = v.config.rules.length > 0;
  for (const rule of v.config.rules) {
    const R = window.CaffeinateRules;
    const box = el("input", { type: "checkbox", checked: rule.enabled });
    box.dataset.id = rule.id;
    box.setAttribute("aria-label", R.label(rule, S));
    box.addEventListener("change", () => act("toggleRule", { id: rule.id }));
    const status = R.statusNode(rule, v, S);
    const text = el("span", { className: "text" },
      el("div", { className: "name", textContent: R.label(rule, S) }),
      el("div", { className: "sentence", textContent: R.sentence(rule, S) }));
    if (status) text.append(status);
    const row = el("label", { className: `pop-rule${rule.enabled ? "" : " off"}` }, box, text);
    list.append(el("li", {}, row));
  }
  if (focusedId) list.querySelector(`[data-id="${focusedId}"]`)?.focus();
  requestAnimationFrame(fit);
}

async function refresh() {
  state = await invoke("get_state");
  S = state.strings;
  render();
}

$("enabled").addEventListener("change", () => act("toggleEnabled"));
$("autostart").addEventListener("change", () => act("toggleAutostart"));
$("resume").addEventListener("click", () => act("resume"));
for (const button of document.querySelectorAll("[data-action]")) {
  button.addEventListener("click", () => act(button.dataset.action));
}

// Keyboard: Esc closes; arrows move between controls.
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    e.preventDefault();
    act("escape");
    return;
  }
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  const focusables = [...document.querySelectorAll("input, button:not([hidden]):not([disabled])")];
  const index = focusables.indexOf(document.activeElement);
  const next = focusables[(index + (e.key === "ArrowDown" ? 1 : -1) + focusables.length) % focusables.length];
  next?.focus();
  e.preventDefault();
});

listen("state-changed", refresh);
listen("popover-shown", () => {
  refresh().then(() => $("enabled").focus());
});
refresh();
