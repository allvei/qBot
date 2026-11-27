---
name: changelog
description: Comprehensive changelog update workflow with user-friendly language validation
---

# Changelog Update Workflow

This workflow ensures consistent, user-focused changelog entries that capture all major features and improvements while avoiding technical jargon.

---

## When to Use This Workflow

Use this workflow when:
- Preparing for a new release
- After completing major features or refactorings
- Before pushing changes that affect user experience
- When version number is updated in Cargo.toml

---

## Phase 1: Gather Commit Information

### Get All Commits Since Last Release

```bash
# Find the date of the last changelog entry
git log --oneline -1 --before="<last_changelog_date>"

# Get all commits since that date
git log --since="<last_changelog_date>" --pretty=format:"%h %s"
```

### Get Detailed Commit Messages

```bash
# Get full commit details for full context
git show --format="%s|%b" --stat <commit_hash1> <commit_hash2> ...
```

### Focus on Key Commit Types

Look for commits with these prefixes:
- `feat:` - New features
- `fix:` - Bug fixes  
- `refactor:` - Code restructuring
- `perf:` - Performance improvements
- `break:` - Breaking changes

---

## Phase 2: Categorize Changes

### User-Facing Categories

**Added** (New capabilities users can experience):
- New commands or slash commands
- New configuration options
- New UI elements or dashboard features
- New automation or behavior changes
- New integrations or connections

**Improved** (Enhanced existing functionality):
- Better performance or responsiveness
- Enhanced user interface or experience
- More reliable or robust behavior
- Better error messages or feedback
- Expanded capabilities of existing features

**Fixed** (Resolved problems):
- Crash or stability issues
- Incorrect behavior or calculations
- Missing or broken functionality
- Performance problems
- User experience issues

**New Commands** (List new slash commands):
- Command name and brief description
- What it does and when to use it

### Developer Categories

**Added** (New developer capabilities):
- New APIs or modules
- New development tools or commands
- New testing capabilities
- New infrastructure or systems

**Refactored** (Code improvements):
- Better code organization or structure
- Improved maintainability
- Enhanced development experience
- Simplified implementations
- Removed technical debt

---

## Phase 3: Write User-Focused Descriptions

## ⚠️ CRITICAL: Jargon Prevention Rules

### Forbidden Technical Terms (Use Alternatives)

| Forbidden Term | User-Friendly Alternative | Example |
|---|---|---|
| Database table | Data storage | "Player data storage" |
| Migration | Data update | "Updated data structure" |
| API | Interface | "Bot interface" |
| Schema | Structure | "Data structure" |
| Repository | Storage | "Data storage" |
| Module | Component | "System component" |
| Function/Method | Feature | "New feature" |
| Parameter | Setting | "New setting" |
| Implementation | Feature | "New feature" |
| Refactoring | Improvement | "Improved system" |
| Performance | Speed | "Faster response" |
| Optimization | Improvement | "Works better" |
| Cache | Memory | "Temporary storage" |
| Thread/Async | Background | "Background processing" |
| Permission | Access | "Access control" |
| Role | Permission | "User permissions" |
| ID | Identifier | "User ID" |
| Hash | Code | "Unique code" |
| Token | Key | "Access key" |

### Translation Examples

❌ **Bad:** "Fixed database migration issues with ELO table being dropped on startup"
✅ **Good:** "Fixed ELO data being wiped on startup"

❌ **Bad:** "Added force parameter to cleanup_team_vcs function"
✅ **Good:** "Team voice channel cleanup now works more reliably"

❌ **Bad:** "Implemented modular settings menu system with reusable components"
✅ **Good:** "Settings interface redesigned with modular components for easier navigation"

❌ **Bad:** "Enhanced error handling throughout the application"
✅ **Good:** "Better error messages when bot lacks permissions to manage channels"

### Description Guidelines

1. **Focus on Benefits, Not Implementation**
   - ❌ "Added force parameter to cleanup_team_vcs"
   - ✅ "Team voice channel cleanup now works more reliably"

2. **Use Simple, Clear Language**
   - ❌ "Implemented modular settings menu system with reusable components"
   - ✅ "Settings interface redesigned with modular components for easier navigation"

3. **Be Specific About User Impact**
   - ❌ "Enhanced error handling"
   - ✅ "Better error messages when bot lacks permissions to manage channels"

4. **Group Related Changes**
   - Combine multiple small improvements into one meaningful point
   - Group related features together (e.g., all voice channel improvements)

### Description Templates

**For New Features:**
- "**[Feature Name]** - [What it does] and [why users should care]."
- "**[Feature Name]** - [Problem it solves] with [key benefit]."

**For Improvements:**
- "**[Area]** now [improvement] for [benefit]."
- "Better [aspect] with [specific improvement]."

**For Fixes:**
- "Fixed [issue] that [problem it caused]."
- "[Area] now [corrected behavior] instead of [previous problem]."

---

## Phase 4: Structure the Changelog Entry

### Format Template

```markdown
__DD.MM.YY__
## Users & Admins
__Added__
- **[Feature]** - [User-focused description]
- **[Feature]** - [User-focused description]

__Improved__
- **[Area]** - [User-focused description]
- **[Area]** - [User-focused description]

__Fixed__
- **[Issue]** - [User-focused description]
- **[Issue]** - [User-focused description]

## New Commands
- **/[command]** - [Brief description of what it does]

## Developers
__Added__
- **[Feature]** - [Developer-focused description]
- **[Feature]** - [Developer-focused description]

__Refactored**
- **[Area]** - [Developer-focused description]
- **[Area]** - [Developer-focused description]
```

### Section Guidelines

1. **Users & Admins** - Everything end users experience, that is Discord Server mods that use and configure the bot as well as the players using the queues.
  This does not include the host of the bot themselves.
2. **New Commands** - Highlight new slash commands separately
3. **Developers** - Technical changes affecting developers

---

## Phase 5: Review and Validate

### Jargon Validation Checklist

- [ ] No database terms (table, migration, schema, repository)
- [ ] No programming terms (function, method, parameter, implementation)
- [ ] No technical terms (API, module, cache, thread, async)
- [ ] No internal system terms (permission, role, ID, hash, token)
- [ ] All descriptions focus on user benefits
- [ ] Technical concepts explained in simple terms
- [ ] No implementation details in user sections

### General Quality Checklist

- [ ] All major commits since last release are covered
- [ ] Descriptions are user-focused and benefit-oriented
- [ ] Related changes are grouped together
- [ ] Format follows the established template
- [ ] Date matches the release date
- [ ] Version number in Cargo.toml is updated

### Validation Commands

```bash
# Check version is updated
grep "version = " Cargo.toml

# Verify no major commits are missing
git log --since="<last_changelog_date>" --pretty=format:"%h %s" | wc -l

# Test cargo check
cargo check

# Check for forbidden jargon terms
grep -i "database\|table\|migration\|schema\|repository\|function\|method\|parameter\|implementation\|api\|module\|cache\|thread\|async\|permission\|role\|id\|hash\|token" CHANGELOG.md
```

---

## Phase 6: Commit and Push

### Commit Message Format

```bash
git add CHANGELOG.md Cargo.toml
git commit -m "docs: add changelog for v0.X.X

- Added comprehensive changelog covering all major features
- Focused on user benefits rather than technical implementation
- Included new commands and developer-focused changes"
```

### Pre-push Validation

The pre-push hook (`hooks/pre-push`) will automatically:
- Check that CHANGELOG.md has been modified
- Verify version number is updated
- Run cargo check to ensure compilation

---

## Examples of Good vs Bad Entries

### Bad (Technical Implementation Focus)
```markdown
- Added force parameter to cleanup_team_vcs for flexible cleanup behavior
- Implemented modular settings menu system with reusable components
- Enhanced database migration system for safer schema changes
- Fixed issues with ELO table being dropped on startup
```

### Good (User Benefit Focus)
```markdown
- **Team voice channel cleanup** - Now works more reliably in different scenarios
- **Settings interface redesigned** - Modular components for easier navigation
- **Better error handling** - Clearer messages when bot lacks permissions
- **ELO wipe** - Fixed player ELO data being wiped on startup
```

---

## Tips for Consistency

1. **Always start with the user impact** - What can users do now that they couldn't before?
2. **Use active voice** - "Games now end automatically" vs "Automatic game ending was added"
3. **Be specific but not overly technical** - Mention what changed, not how it was implemented
4. **Group related items** - All voice channel improvements together, all dashboard changes together
5. **Keep descriptions concise** - One clear benefit per bullet point

---

## Automation Notes

The pre-push hook (`hooks/pre-push`) enforces:
- CHANGELOG.md must be modified when version changes
- Version must be semantic (follows pattern X.Y.Z)
- Project must compile successfully

This ensures changelog updates are never forgotten and maintain quality standards.

---

## Quick Reference: Common Translations

| Technical Term | User-Friendly Version |
|---|---|
| Database table/data | Player data/user data |
| Migration/update | Data update/structure update |
| API/interface | Bot interface/system interface |
| Schema/structure | Data structure/system structure |
| Function/method | Feature/option |
| Parameter/setting | Setting/option |
| Implementation/code | Feature/system |
| Refactoring/improvement | Improved system/better system |
| Performance/speed | Faster response/quicker |
| Optimization/improvement | Works better/Improved |
| Cache/memory | Temporary storage/memory |
| Thread/async/background | Background processing |
| Permission/access | Access/control |
| Role/permission | User permissions/access |
| ID/identifier | User ID/identifier |
| Hash/code | Unique code/special code |
| Token/key | Access key/security key |
