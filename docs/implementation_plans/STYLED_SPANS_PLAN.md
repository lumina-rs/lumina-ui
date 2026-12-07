# Styled Spans in Text and Editable Fields

The design document of record for styled spans across `lumina` and `lumina-ui` lives in the `lumina` repository at:

- `../lumina/docs/implementation_plans/STYLED_SPANS_PLAN.md`

It covers the engine primitive (`StyledSpan`, `SpanStyle` decorations/backgrounds, `TextContent`/`PositionedText`/`QueuedText`, `TextMeasurer::measure_rich_text`, all four text lanes, decoration quads, and `TextHitCache`) as well as the `lumina-ui` consumer surface (`text_input().spans(...)`, `text_area().spans(...)` with IME preedit shifting/underlining, and migrating `rich_label` onto `View::rich_text`).
