# Investigate

## Metadata

- **Menu:** Query
- **Action ID:** `query.investigate`
- **Scenario file:** `query-investigate.md`
- **Product status:** implemented

## When the item is enabled

Enabled when a single tracked file (changed, unchanged, or in an initialized submodule) is selected in Changes and no blocking Git read/write operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Open a repository with multiple commits modifying a tracked file.

## Tester actions

1. Select a tracked file in **Changes**.
2. Open **Query → Investigate** (or right-click the file and choose **Investigate**).
3. Inspect the initial **Line Range** (`1..50`) results in the commit list and unified diff patch pane.
4. Switch mode to **Text (-S)**, enter a string added or removed in history, and click **Search** (or press Enter).
5. Try **Regex (-G)** and **Symbol (-L)** modes as well.
6. Select a commit and click **Blame at Commit**, **Blame Parent**, or **Open in Log**.

## Expected result

- Matching commits appear in the top list with short OID, date, author, and subject.
- Selecting a commit displays its commit message and colored unified diff patch.
- Cross-navigation buttons open Blame at the chosen commit/parent or open the commit in the History window.
