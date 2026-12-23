# Blame

## Metadata

- **Menu:** Query
- **Action ID:** `query.blame`
- **Scenario file:** `query-blame.md`
- **Product status:** implemented

## When the item is enabled

Enabled when a single tracked file (changed, unchanged, or in an initialized submodule) is selected in Changes and no blocking Git read/write operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Open a repository with at least two commits touching a tracked file.

## Tester actions

1. Select a tracked file in **Changes**.
2. Open **Query → Blame** (or right-click the file and choose **Blame**).
3. Click a line to inspect its commit metadata in the bottom details pane.
4. Toggle **Ignore Whitespace** or type in the filter box.
5. Click **Blame Previous Revision** (if available) and verify **Back** / **Forward** / **Working Tree** navigation.
6. Click **Investigate Line** to open the Investigate window pre-filled for that line.

## Expected result

- The Blame window opens showing commit short hash, author, date, line number, and source code for each line.
- Selecting a line highlights all lines from the same commit and shows commit summary and actions.
- Navigating to a previous revision reloads blame at that parent commit and enables **Back** and **Working Tree**.
