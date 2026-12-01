// Shared by the rules window and the tray popover: how a rule is named,
// described and what its live status says.
window.CaffeinateRules = {
  label(rule, S) {
    return rule.kind === "anyTerminal" ? S.anyTerminal : rule.name;
  },
  sentence(rule, S) {
    if (rule.kind === "anyTerminal") return S.anyTerminalHelp;
    return (rule.kind === "process" ? S.whileRunning : S.whileOpen).replace("{name}", rule.name);
  },
  // null when the rule is disabled (no status shown).
  status(rule, view, S) {
    if (!rule.enabled) return null;
    if (view.active.includes(rule.id)) {
      const named = rule.kind === "anyTerminal" && view.matchingLabels[rule.id];
      return { cls: "on", text: named ? S.keepingAwakeNamed.replace("{name}", named) : S.keepingAwakeNow, help: S.keepingAwakeHelp };
    }
    if (view.matching.includes(rule.id)) return { cls: "held", text: S.heldBack, help: view.summary };
    return { cls: "", text: S.waitingToOpen, help: S.waitingHelp };
  },
  // Status element: dot + text, with tooltip and accessible label.
  statusNode(rule, view, S) {
    const status = this.status(rule, view, S);
    if (!status) return null;
    const node = document.createElement("span");
    node.className = `rule-status ${status.cls}`;
    node.title = status.help;
    node.setAttribute("aria-label", `${status.text}. ${status.help}`);
    const dot = document.createElement("span");
    dot.className = `dot${status.cls === "on" ? " on" : ""}`;
    dot.setAttribute("aria-hidden", "true");
    const text = document.createElement("span");
    text.textContent = status.text;
    node.append(dot, text);
    return node;
  },
};
