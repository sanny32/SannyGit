# Edit Message…

- **Menu** — Branch, Journal commit context menu, and History commit context menu
- **Action ID** — `branch.edit_commit_message`

Use a disposable repository with at least two commits on a local branch.

1. Select an older commit and choose **Edit Message…**.
2. Check that the dialog opens with the subject and body. Change both, using Enter to insert a newline.
3. Save and wait for the journal to reload.
4. Check that the selected commit has the new message, its descendants have new IDs, and their messages and trees are preserved. Check that staged and unstaged changes are preserved.
5. Repeat on HEAD, then open the dialog again and cancel. Verify that cancelling leaves the commit ID unchanged.
6. Open history across all branches and try saving an edit to a commit reachable only from another branch. Expect an error and verify that neither branch moves.
7. Push a branch containing the original commit to a disposable remote. With **Preferences → Remote → Allow modifying pushed commits** off, **Edit Message…** shows a warning before opening the editor.
8. Enable that preference and repeat. Saving updates the local branch. Check that the remote branch still has its original tip.
