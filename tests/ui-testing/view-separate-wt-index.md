# Separate Working Tree and Index

- **Menu** — View
- **Action ID** — `view.separate_wt_index`

1. In a disposable repository, stage a change to a tracked file, then edit that
   file again. Create another file and leave it untracked.
2. Enable **View → Separate Working Tree and Index**.
3. Select each row for the partially staged file. The **Staged** row shows the
   HEAD-to-index diff, and the **Unstaged** row shows the index-to-working-tree
   diff. The untracked file appears only under **Unstaged**.
4. Verify the **Unstaged** table is above the **Staged** table. Drag the divider
   and scroll each table independently. Each table keeps its column headers.
5. Enable **Show Only Staged Files**. The **Staged** table fills the list area.
6. Turn off both options. The file list returns to one row per file.
