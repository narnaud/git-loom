# git-loom completions for PowerShell
# Add to your $PROFILE: Invoke-Expression (&git-loom completions powershell | Out-String)

$_gitLoomCompleter = {
    param($wordToComplete, $commandAst, $cursorPosition)

    # Every subcommand, in the order `git-loom --help` groups them. Aliases that
    # are a distinct word (fixup, rm, ...) are listed next to the command they
    # stand for; the ones that merely abbreviate it (ci, sh, ...) still work but
    # are left out to keep the list readable.
    $commands = @(
        # Workflow
        @{ Name = 'init'; Description = 'Initialize a new integration branch tracking a remote' },
        @{ Name = 'update'; Description = 'Pull-rebase the integration branch and update submodules' },
        @{ Name = 'push'; Description = 'Push a feature branch to remote' },
        @{ Name = 'pr'; Description = 'Alias of push' },
        @{ Name = 'agent'; Description = 'Install the loom skill for AI agents' },
        # Staging
        @{ Name = 'add'; Description = 'Stage files using short IDs, paths, or zz for all' },
        # Commits
        @{ Name = 'commit'; Description = 'Create a commit on a feature branch' },
        @{ Name = 'fold'; Description = 'Amend, fixup, or move commits' },
        @{ Name = 'amend'; Description = 'Alias of fold' },
        @{ Name = 'fixup'; Description = 'Alias of fold' },
        @{ Name = 'mv'; Description = 'Alias of fold' },
        @{ Name = 'rub'; Description = 'Alias of fold' },
        @{ Name = 'absorb'; Description = 'Absorb working tree changes into originating commits' },
        @{ Name = 'split'; Description = 'Split a commit into two sequential commits' },
        @{ Name = 'swap'; Description = 'Swap two commits within the same sequence' },
        @{ Name = 'reword'; Description = 'Reword a commit message or rename a branch' },
        @{ Name = 'drop'; Description = 'Drop a change, a commit, or a branch from history' },
        @{ Name = 'rm'; Description = 'Alias of drop' },
        # Branches
        @{ Name = 'branch'; Description = 'Create a feature branch' },
        @{ Name = 'merge'; Description = 'Merge an existing branch into integration' },
        @{ Name = 'unmerge'; Description = 'Remove a branch from integration' },
        @{ Name = 'switch'; Description = 'Switch to any branch for testing (without merging)' },
        @{ Name = 'worktree'; Description = 'Manage worktrees, each with its own integration branch' },
        # Inspection
        @{ Name = 'status'; Description = 'Show the branch-aware status' },
        @{ Name = 'tui'; Description = 'Interactive status TUI (tree + diff, with actions)' },
        @{ Name = 'gui'; Description = 'Open the window (board + diff, with actions)' },
        @{ Name = 'show'; Description = 'Show the diff and metadata for a commit (like git show)' },
        @{ Name = 'diff'; Description = 'Show a diff using short IDs (like git diff)' },
        @{ Name = 'trace'; Description = 'Show the latest command trace' },
        # Recovery
        @{ Name = 'continue'; Description = 'Resume a paused operation after resolving conflicts' },
        @{ Name = 'abort'; Description = 'Cancel a paused operation and restore original state' }
    )

    # Alias -> the command whose flags apply. Includes the abbreviations that
    # are not offered above, so typing one still completes its flags.
    $aliases = @{
        'up' = 'update'; 'pr' = 'push'; 'ci' = 'commit'
        'amend' = 'fold'; 'fixup' = 'fold'; 'mv' = 'fold'; 'rub' = 'fold'
        'rw' = 'reword'; 'rm' = 'drop'; 'br' = 'branch'; 'sw' = 'switch'; 'wt' = 'worktree'
        'sh' = 'show'; 'di' = 'diff'; 'cont' = 'continue'
    }

    $helpFlags = @(
        @{ Name = '-h'; Description = 'Show help information' },
        @{ Name = '--help'; Description = 'Show help information' }
    )

    # Only valid before the subcommand.
    $topFlags = @(
        @{ Name = '--no-color'; Description = 'Disable colored output' },
        @{ Name = '--theme'; Description = 'Color theme: auto, dark, or light' },
        @{ Name = '--version'; Description = 'Show version information' }
    ) + $helpFlags

    $themeValues = @('auto', 'dark', 'light')
    $layoutValues = @('stacked', 'side-by-side')

    # Tokens already typed, minus the one under the cursor (it is a prefix).
    $tokens = @($commandAst.ToString() -split '\s+' | Where-Object { $_ -ne '' })
    if ($wordToComplete -and $tokens.Count -gt 1 -and $tokens[-1] -eq $wordToComplete) {
        $tokens = $tokens[0..($tokens.Count - 2)]
    }

    # `--theme <Tab>` completes its values.
    if ($tokens.Count -gt 0 -and $tokens[-1] -eq '--theme') {
        return $themeValues | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
            [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', 'Color theme')
        }
    }

    # `--layout <Tab>` completes its values.
    if ($tokens.Count -gt 0 -and $tokens[-1] -eq '--layout') {
        return $layoutValues | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
            [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', 'Pane layout')
        }
    }

    # Find the subcommand, skipping any global flag (and the value of --theme).
    $subcommand = $null
    $subIndex = -1
    for ($i = 1; $i -lt $tokens.Count; $i++) {
        if ($tokens[$i] -match '^-') {
            if ($tokens[$i] -eq '--theme') { $i++ }
            continue
        }
        $subcommand = $tokens[$i]
        $subIndex = $i
        break
    }

    # Nothing decided yet: offer the subcommands, or the global flags.
    if ($null -eq $subcommand) {
        $candidates = if ($wordToComplete -match '^-') { $topFlags } else { $commands }
        return $candidates | Where-Object { $_.Name -like "$wordToComplete*" } | ForEach-Object {
            [System.Management.Automation.CompletionResult]::new($_.Name, $_.Name, 'ParameterValue', $_.Description)
        }
    }

    if ($aliases.ContainsKey($subcommand)) { $subcommand = $aliases[$subcommand] }

    $subFlags = @()
    switch ($subcommand) {
        'update' {
            $subFlags = @(
                @{ Name = '-y'; Description = 'Remove merged and gone branches without asking' },
                @{ Name = '--yes'; Description = 'Remove merged and gone branches without asking' }
            )
        }
        'push' {
            $subFlags = @(
                @{ Name = '--no-pr'; Description = 'Push without creating a PR or Gerrit review' },
                @{ Name = '-f'; Description = 'Push with --force instead of --force-with-lease' },
                @{ Name = '--force'; Description = 'Push with --force instead of --force-with-lease' },
                @{ Name = '--title'; Description = 'Title of the PR created for this branch' },
                @{ Name = '--draft'; Description = 'Mark the PR as a draft, or the Gerrit review as work in progress' },
                @{ Name = '--wip'; Description = 'Alias of --draft' }
            )
        }
        'add' {
            $subFlags = @(
                @{ Name = '-p'; Description = 'Interactively select hunks to stage' },
                @{ Name = '--patch'; Description = 'Interactively select hunks to stage' },
                @{ Name = '--hunks'; Description = 'Hunk id to pick, once per id (needs --hunks-from)' },
                @{ Name = '--hunks-from'; Description = 'Fingerprint of the listing --hunks came from' }
            )
        }
        'commit' {
            $subFlags = @(
                @{ Name = '-b'; Description = 'Target feature branch' },
                @{ Name = '--branch'; Description = 'Target feature branch' },
                @{ Name = '-l'; Description = 'Loose commit on the integration branch' },
                @{ Name = '--loose'; Description = 'Loose commit on the integration branch' },
                @{ Name = '-m'; Description = 'Commit message' },
                @{ Name = '--message'; Description = 'Commit message' },
                @{ Name = '-p'; Description = 'Interactively select hunks to stage' },
                @{ Name = '--patch'; Description = 'Interactively select hunks to stage' },
                @{ Name = '--hunks'; Description = 'Hunk id to pick, once per id (needs --hunks-from)' },
                @{ Name = '--hunks-from'; Description = 'Fingerprint of the listing --hunks came from' }
            )
        }
        'fold' {
            $subFlags = @(
                @{ Name = '-c'; Description = 'Create a new branch from the source commit(s)' },
                @{ Name = '--create'; Description = 'Create a new branch from the source commit(s)' },
                @{ Name = '-p'; Description = 'Interactively select hunks to fold' },
                @{ Name = '--patch'; Description = 'Interactively select hunks to fold' },
                @{ Name = '--above'; Description = 'Move the source commit(s) above this commit' },
                @{ Name = '--below'; Description = 'Move the source commit(s) below this commit' },
                @{ Name = '--hunks'; Description = 'Hunk id to pick, once per id (needs --hunks-from)' },
                @{ Name = '--hunks-from'; Description = 'Fingerprint of the listing --hunks came from' }
            )
        }
        'absorb' {
            $subFlags = @(
                @{ Name = '-n'; Description = 'Show what would be absorbed without making changes' },
                @{ Name = '--dry-run'; Description = 'Show what would be absorbed without making changes' }
            )
        }
        'split' {
            $subFlags = @(
                @{ Name = '-m'; Description = 'Message for the first commit' },
                @{ Name = '--message'; Description = 'Message for the first commit' },
                @{ Name = '-p'; Description = 'Interactively pick hunks for the first commit' },
                @{ Name = '--patch'; Description = 'Interactively pick hunks for the first commit' },
                @{ Name = '--hunks'; Description = 'Hunk id to pick, once per id (needs --hunks-from)' },
                @{ Name = '--hunks-from'; Description = 'Fingerprint of the listing --hunks came from' }
            )
        }
        'reword' {
            $subFlags = @(
                @{ Name = '-m'; Description = 'New message or branch name' },
                @{ Name = '--message'; Description = 'New message or branch name' }
            )
        }
        'drop' {
            $subFlags = @(
                @{ Name = '-y'; Description = 'Skip confirmation prompt' },
                @{ Name = '--yes'; Description = 'Skip confirmation prompt' }
            )
        }
        'status' {
            $subFlags = @(
                @{ Name = '-f'; Description = 'Show files changed in each commit' },
                @{ Name = '--files'; Description = 'Show files changed in each commit' },
                @{ Name = '-n'; Description = 'Number of commits to show at and before the base' },
                @{ Name = '--context'; Description = 'Number of commits to show at and before the base' },
                @{ Name = '-a'; Description = 'Show all branches including hidden ones' },
                @{ Name = '--all'; Description = 'Show all branches including hidden ones' }
            )
        }
        { $_ -in 'tui', 'gui' } {
            $subFlags = @(
                @{ Name = '--layout'; Description = 'Arrange the panes stacked or side by side' }
            )
        }
        'diff' {
            # Git's own options go after a `--`, so only loom's are listed.
            $subFlags = @(
                @{ Name = '--staged'; Description = 'Show staged changes (index vs HEAD)' },
                @{ Name = '--cached'; Description = 'Alias of --staged' },
                @{ Name = '-a'; Description = 'Show all changes, staged and unstaged' },
                @{ Name = '--all'; Description = 'Show all changes, staged and unstaged' },
                @{ Name = '--remote'; Description = 'Show what you changed in a branch or commit since it was pushed' }
            )
        }
        'agent' {
            # The sub-subcommand is the first non-flag token after `agent`.
            $agentSubcommand = $null
            for ($i = $subIndex + 1; $i -lt $tokens.Count; $i++) {
                if ($tokens[$i] -match '^-') { continue }
                $agentSubcommand = $tokens[$i]
                break
            }

            if ($null -eq $agentSubcommand -and -not ($wordToComplete -match '^-')) {
                $agentSubs = @(
                    @{ Name = 'install'; Description = 'Install the loom skill for an AI agent' }
                )
                return $agentSubs | Where-Object { $_.Name -like "$wordToComplete*" } | ForEach-Object {
                    [System.Management.Automation.CompletionResult]::new($_.Name, $_.Name, 'ParameterValue', $_.Description)
                }
            }

            if ($agentSubcommand -eq 'install') {
                if (-not ($wordToComplete -match '^-')) {
                    return @('claude') | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
                        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', 'Claude Code')
                    }
                }
                $subFlags = @(
                    @{ Name = '--project'; Description = 'Install into the repository instead of the home directory' }
                )
            }
        }
        'branch' {
            $subFlags = @(
                @{ Name = '--on'; Description = 'Where the new branch starts' }
            )
        }
        'merge' {
            $subFlags = @(
                @{ Name = '-a'; Description = 'Also show remote branches' },
                @{ Name = '--all'; Description = 'Also show remote branches' },
                @{ Name = '--pr'; Description = 'Merge a pull request' },
                @{ Name = '--foreign'; Description = 'Never rewrite or push the branch' }
            )
        }
        'worktree' {
            $worktreeSubcommand = $null
            for ($i = $subIndex + 1; $i -lt $tokens.Count; $i++) {
                if ($tokens[$i] -match '^-') { continue }
                $worktreeSubcommand = $tokens[$i]
                break
            }

            if ($null -eq $worktreeSubcommand -and -not ($wordToComplete -match '^-')) {
                $worktreeSubs = @(
                    @{ Name = 'new'; Description = 'Create a worktree with its own integration branch' },
                    @{ Name = 'list'; Description = 'List the worktrees with their short IDs' },
                    @{ Name = 'ls'; Description = 'Alias of list' },
                    @{ Name = 'drop'; Description = 'Remove a worktree' },
                    @{ Name = 'rm'; Description = 'Alias of drop' },
                    @{ Name = 'path'; Description = 'Print a worktree path' }
                )
                return $worktreeSubs | Where-Object { $_.Name -like "$wordToComplete*" } | ForEach-Object {
                    [System.Management.Automation.CompletionResult]::new($_.Name, $_.Name, 'ParameterValue', $_.Description)
                }
            }
            $subFlags = @()
            if ($worktreeSubcommand -in 'drop', 'rm') {
                $subFlags = @(
                    @{ Name = '-y'; Description = 'Skip confirmation prompt' },
                    @{ Name = '--yes'; Description = 'Skip confirmation prompt' }
                )
            }
        }
    }

    # Only offer flags once the user commits to one, so that plain words fall
    # back to PowerShell's file completion (commit, add, fold, ... take paths).
    if (-not ($wordToComplete -match '^-')) { return }

    $allFlags = $subFlags + $helpFlags
    $allFlags | Where-Object { $_.Name -like "$wordToComplete*" } | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_.Name, $_.Name, 'ParameterValue', $_.Description)
    }
}

# Completers bind to the typed name, never through an alias: `loom` is named
# up front for an alias defined later, others only if they already exist.
$_gitLoomNames = @('git-loom', 'loom') + @(Get-Alias -ErrorAction SilentlyContinue | Where-Object { $_.Definition -match '(^|[\\/])git-loom(\.exe)?$' } | Select-Object -ExpandProperty Name)
Register-ArgumentCompleter -Native -CommandName $_gitLoomNames -ScriptBlock $_gitLoomCompleter
