// Positive action belongs to this Nova workspace, before any native relay or prepared text.
async function confirm(workspace, editor, current) {
  if (!current() || workspace.activeTextEditor !== editor) return false;
  const chosen = await new Promise((resolve) =>
    workspace.showActionPanel(
      "Insert Neb's prepared new text at the caret in this source editor? Existing source was not sent to Neb.",
      { buttons: ["Cancel", "Apply"] },
      resolve,
    ),
  );
  return chosen === 1 && current() && workspace.activeTextEditor === editor;
}
module.exports = { confirm };
