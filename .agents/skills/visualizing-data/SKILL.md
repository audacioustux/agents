---
name: visualizing-data
description: Use when building or reviewing charts, graphs of measurements, dashboard KPIs or interactive reports, especially when totals disagree with a breakdown, filters change a comparison or the plotted trend looks misleading.
uses:
  - name: building-accessible-interfaces
    source: audacioustux/agents
---

# Visualizing Data

Name the question the figure answers, the unit, the population and the period. “Which district has the most homes without power?” needs counts. “Where is the largest share without power?” also needs the total homes served in each district, including those without power. The two rankings can be opposites.

## Calculate before formatting

For an overall share, divide the sum of the parts by the sum of their bases. That requires disjoint groups covering the intended population. For overlapping groups, get deduplicated counts or show the groups separately. An average of team percentages answers a different question, giving each team equal weight.

Apply the same selection to the original counts in both periods. Compute the marks and the difference from **unrounded** ratios. Round each label only at the end. A rise from 1/3 to 2/3 displays as 33.3% to 66.7%, up **33.3 percentage points**, not 33.4. Relative growth divides by the earlier rate and is undefined when that rate is zero.

| Symptom | Correction |
| --- | --- |
| Rounded parts sum to 99.9% | Reconcile the raw counts first. If only rounding explains the difference, note it rather than silently changing a category. |
| A reporting gap appears as a fall to zero | Leave a gap. If a group is missing, withhold the full total or label the narrower coverage and compare like with like. |
| A dash stands for every missing number | Say which: nothing selected, report pending, or no eligible cases (0/0). None supports a rate comparison. A measured 0/20 is **0%**. |
| One failure looks like none, or a small rise reads “unchanged” | Preserve nonzero values and direction below display precision, e.g. “up <0.1 pp”. Reserve exact zero and 100% for the actual endpoints. |

## Check what the reader sees

Use a table for exact lookup. Compare magnitudes with lengths from zero on a common scale. A line showing change can use a narrower labelled range. Don't smooth in a peak that wasn't measured or claim a cause from timing alone.

Give the chart a name and make its comparison and underlying values available in text or a table, not only on hover. Distinguish series with direct labels, patterns or shapes, not colour alone. For contrast and interaction use `building-accessible-interfaces` if available; otherwise check required graphical marks against adjacent colours (3:1) and provide the same details and actions without a mouse.

Change a filter, then clear it. Check the headline, marks, labels and text alternative against the source counts each time. A correct table beside a stale chart still gives two answers.
