# Interface review

The [study of interface prototypes](https://arxiv.org/abs/2605.15124) found that ease of use and originality can diverge. [Anthropic’s design notes](https://claude.com/resources/articles/improving-frontend-design-through-skills) and [examples of repeated UI patterns](https://kesai.dev/design/tells) point to predictable layouts, excessive labels, repeated cards and decorative treatments. These are design prompts. They cannot establish how an interface was authored.

## Checklist

- Start with the task and the selected repository. Give the primary action a specific verb.
- Use typography, alignment and dividers to group related data. Remove duplicate headings, redundant icons, ornamental badges and tilted panels.
- Keep the palette small. Use words to distinguish a proven limit, a tested example and missing evidence.
- Keep the result with its inputs. Put long source and setup details behind named controls. Show assumptions before approval.
- Give each empty state a next step. Preserve input after a mistake, explain what to fix and confirm a successful save.
- Check the keyboard path, visible focus, contrast, touch targets and reflow at 320 pixels. Repeat with real values, long paths and errors.

The interaction checks follow [Nielsen’s heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/), [empty-state guidance](https://www.nngroup.com/articles/empty-state-interface-design/), [GitHub Primer on disclosure](https://primer.style/product/ui-patterns/progressive-disclosure/), [GOV.UK on errors](https://design-system.service.gov.uk/components/error-message/) and [WCAG 2.2](https://www.w3.org/TR/WCAG22/).

## Screen audit

| View | First-use issue | What to verify |
| --- | --- | --- |
| Navigation | Six small tabs competed for phone width. | The menu lists the same destinations as desktop. The current repository stays visible on project pages. |
| Behavior map | Repository entry, search and questions shared the same page. | Scan results and evidence by column. Open one entry. Filter to no results, then clear the filter. |
| Add repository | Public access was confused with GitHub App setup. | Paste a URL without signing in. Correct a bad link in place. Private setup is a separate path. |
| Ask | The full map repeated beneath each answer. | Pick a suggested question, inspect its scope and create a rule. Try an unsupported condition and ask again. |
| Rulebook | Two empty-state actions led to the same place. Raw setup data competed with the saved decision. | Choose a behavior, see the expected value and reason, save and reopen it. Check the exact inputs and the evidence behind its status. |
| Pull requests | The page repeated installation instructions and suggested a number on public previews. | Use a link for a public PR. Review the sample boundary, expand a change and compare the before and after results. |
| History | Empty history offered little explanation. | Follow a next step from a clean session. Revisit after a decision to see the actor, reason and time. |
| Playground | Code, scope and results competed for attention. | Edit an input range and compare. Inspect an example and review a change. Check the stacked editors on a phone. |
| Guided demo | A second card and label system added noise. | Follow all five steps through a broken rule and undo. Keep approval, saving and checking separate. |

This is a walkthrough and accessibility review. There was no participant study of Parallax. The [interface decision](decisions/0143-workspace.md) describes the scope and the remaining limits.
