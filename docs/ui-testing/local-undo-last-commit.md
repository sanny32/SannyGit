# Undo Last Commit…

- **Menu:** Local
- **Action ID:** `local.undo_last_commit`

Use an isolated test repository. On a checked-out local branch, make a root
commit and a second unpublished commit that modifies a tracked file.

1. Open **Local → Undo Last Commit…**. Verify that the preview shows the local
   branch, its HEAD and the parent commit as the target. Cancel and check that
   the branch tip and staged and unstaged changes are unchanged.
2. Open the dialog again and choose **Keep Staged**. Verify that the dialog
   closes, the status bar reports success, the branch moves to the parent and
   the committed change appears in the index.
3. Recommit the change and repeat with **Keep Unstaged**. Verify that the
   branch moves to the parent and the committed change is now unstaged.
4. Recommit the change and stage an additional edit. Verify that **Keep
   Unstaged** is disabled. Choose **Keep Staged** and verify that the additional
   staged edit is preserved.
5. Repeat on a branch whose tip is a root or merge commit, or whose tip is
   contained in a locally known remote-tracking branch. Verify that a modal
   explains the refusal and the branch tip stays in place. Also verify the
   refusal with detached HEAD.
6. Review an eligible commit, move HEAD from a separate terminal in the test
   repository and confirm the old preview. Verify that Undo refuses to apply.
