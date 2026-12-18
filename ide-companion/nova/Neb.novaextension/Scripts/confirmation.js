// Positive action belongs to this Nova workspace, before any native relay or prepared text.
async function confirm(workspace, editor, current) {
  if (!current() || workspace.activeTextEditor !== editor) return false;
  const chosen = await new Promise((resolve) =>
    workspace.showActionPanel(
      "Apply Neb's prepared text to the caret or selection in this source editor? The current document was not shared.",
      { buttons: ["Cancel", "Apply"] },
      resolve,
    ),
  );
  return chosen === 1 && current() && workspace.activeTextEditor === editor;
}

module.exports = { confirm };
