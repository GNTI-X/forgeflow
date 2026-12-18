# Design System (`design.md`)

> Art direction and component rules. Real token values live in your CSS/theme files.

## Visual Direction
- **Aesthetic**: Clean, high-contrast, minimal.
- **Typography**: Clear hierarchy; reserve accent colors for primary actions only.
- **Truthfulness Rule**: Never invent fake testimonials, logos, or usage metrics. Ask before substituting stock photos.

## Token Map
- Background / Surface: `var(--bg-surface)`
- Primary Ink: `var(--text-primary)`
- Accent Action: `var(--accent-primary)`
- Radius & Spacing Scale: `var(--radius-md)`

## Verification Checklist
- [ ] Checked desktop (`1440px`) and mobile (`390px`) layouts.
- [ ] Interactive states (hover, focus, disabled, loading, error) verified.
