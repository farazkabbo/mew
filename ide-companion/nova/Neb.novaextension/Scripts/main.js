const core = require("./core");
const { Source } = require("./source");
const { Wire } = require("./wire");
const trust = require("./trust");
const { confirm } = require("./confirmation");
let epoch = 0,
  active = null;

function stop() {
  epoch++;
  if (active) {
    active.source.close();
    if (active.wire) active.wire.close();
    active = null;
  }
}

async function apply(editor, rewrite = false) {
  stop();
  const generation = epoch;
  core.requireValue(TextEditor.isTextEditor(editor));
  if (!rewrite && !(await confirm(nova.workspace, editor, () => generation === epoch))) return;
  const source = new Source(
    nova,
    { TextEditor, Range, InsertTextFormat },
    editor,
    () => epoch === generation,
    () => {
      if (epoch === generation && active) stop();
    },
  );
  const transaction = { source, wire: null };
  active = transaction;
  let timer;
  try {
    const pin = await trust.saved(nova, { Process });
    core.requireValue(source.current() && active === transaction);
    const process = new Process(pin.helper, {
      args: [rewrite ? "--nova-rewrite" : "--nova-editor"],
      stdio: ["pipe", "pipe", "ignore"],
      shell: false,
      cwd: "/",
    });
    const wire = new Wire(process);
    transaction.wire = wire;
    // The native helper authenticates the installed Nova runtime and derives the host PID.
    timer = setTimeout(
      () => {
        if (active === transaction) stop();
      },
      rewrite ? 130000 : 5000,
    );
    process.start();
    const pid = core.host(await wire.read());
    const clock = {
      uuid: () => nova.crypto.randomUUID(),
      now: () => Date.now(),
    };
    const outcome = rewrite
      ? await core.rewrite(wire, source.captured, pid, source, clock)
      : await core.transact(wire, source.captured, pid, source, clock);
    // Let the helper forward Result before cleanup; killing it immediately can lose the ACK.
    await wire.finish();
    if (outcome !== true)
      nova.workspace.showWarningMessage(
        outcome === false
          ? "Neb refused the prepared edit because its source context changed."
          : "The edit result is uncertain. Inspect the source and use normal Undo if needed. Neb will not retry it.",
      );
  } catch (_) {
    // Never display errors from transport, source or signature tools: they may contain data.
    nova.workspace.showWarningMessage(
      source.queued
        ? "The edit result is uncertain. Inspect the source and use normal Undo if needed. Neb will not retry it."
        : "Neb could not apply this prepared edit. Check source focus, native approval and companion trust.",
    );
  } finally {
    clearTimeout(timer);
    source.close();
    if (transaction.wire) transaction.wire.close();
    if (active === transaction) active = null;
  }
}

exports.activate = function () {
  nova.subscriptions.add(
    nova.commands.register("app.neb.source.apply", (editor) =>
      apply(editor).catch(() => {
        nova.workspace.showWarningMessage(
          "Select one writable local source editor before applying a prepared edit.",
        );
      }),
    ),
    nova.commands.register("app.neb.source.rewrite", (editor) =>
      apply(editor, true).catch(() => {
        nova.workspace.showWarningMessage(
          "Select text in one writable local source editor before asking Neb to rewrite it.",
        );
      }),
    ),
  );
  nova.subscriptions.add(
    nova.commands.register("app.neb.source.trust", () => {
      stop();
      return trust
        .choose(nova, { Process })
        .catch(() => nova.workspace.showWarningMessage("Neb companion trust was not changed."));
    }),
  );
  nova.subscriptions.add(
    nova.commands.register("app.neb.source.reset", () => {
      stop();
      trust.reset(nova);
    }),
  );
  nova.subscriptions.add(nova.commands.register("app.neb.source.cancel", stop));
  nova.subscriptions.add(nova.config.onDidChange(trust.PIN, stop));
};
exports.deactivate = stop;
