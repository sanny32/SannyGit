# Show Files From Submodules

- **Menu** — View
- **Action ID** — `view.show_submodule_files`

1. In a disposable superproject, initialize a submodule. Stage a change in the
   submodule, make another edit to that file, and create an untracked file.
2. Enable **View → Show Files From Submodules**. Wait for the background read.
   The child files appear with paths relative to the superproject. The parent
   gitlink still has its own row.
3. Select a child file. Its preview shows changes from the submodule. With
   **Separate Working Tree and Index** enabled, the partially staged file
   appears in both tables and each row opens its own side of the diff.
4. Click the child row’s **Index** checkbox or use **Stage** and **Unstage**
   from its context menu. Verify the
   owning submodule’s index changes and the parent index stays the same.
   Unstaging preserves the file’s working-tree contents.
5. Right-click a child file and choose **Rename…**, **Discard…**, or **Log**.
   The parent repository remains selected. Check that the dialog or history
   belongs to the submodule and that closing it returns to the same file list.
6. Turn off the option. Child rows and the child preview disappear. An
   uninitialized submodule contributes no child files.
