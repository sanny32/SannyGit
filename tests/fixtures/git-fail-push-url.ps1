# Git wrapper for tests: fails when `git config --replace-all remote.origin.pushurl` runs.
param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$GitCommand
)

$rejectPushUrl = $false
foreach ($arg in $GitCommand) {
    if ($arg -eq '--replace-all') {
        $rejectPushUrl = $true
    }
    elseif ($rejectPushUrl -and $arg -eq 'remote.origin.pushurl') {
        exit 1
    }
}

& git @GitCommand
exit $LASTEXITCODE