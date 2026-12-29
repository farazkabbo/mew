const test = require("node:test");
const assert = require("node:assert/strict");
const { confirm } = require("../Neb.novaextension/Scripts/confirmation");
test("only explicit Apply in the same live workspace authorizes the source command", async () => {
  for (const answer of [0, null, 1]) {
    const editor = {};
    const workspace = {
      activeTextEditor: editor,
      showActionPanel: (_message, options, done) => {
        assert.deepEqual(options.buttons, ["Cancel", "Apply"]);
        done(answer);
      },
    };
    assert.equal(await confirm(workspace, editor, () => true), answer === 1);
  }
  const editor = {};
  let live = true;
  const workspace = {
    activeTextEditor: editor,
    showActionPanel: (_m, _o, done) => {
      live = false;
      done(1);
    },
  };
  assert.equal(await confirm(workspace, editor, () => live), false);
  workspace.showActionPanel = (_m, _o, done) => {
    workspace.activeTextEditor = {};
    done(1);
  };
  live = true;
  assert.equal(await confirm(workspace, editor, () => live), false);
});
