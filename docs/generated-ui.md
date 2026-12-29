# Generated interface in the chat

The model writes a named code block inside its reply, and each app draws it with its own tools: GPUI on the computer, SwiftUI on the iPhone and Compose on Android. It travels as text, so the link between computer and phone does not change. A half-written block shows a placeholder. A block that cannot be understood shows the reason and its code; it never breaks the reply. Unknown fields are ignored.

Rules for all of them: only `https` in `url` and `image`; nothing is executed; pressing opens a link or a map, or **writes down** a message without sending it. Only the answer to `ask` is sent when you finish it. At most 24 items. Nothing missing is made up: without `rating` there are no stars.

## `chart`

The reference is `apps/desktop/src/cards/spec.rs` (what is read) and `chart.rs`, `pie.rs` and `ink.rs` (how it is drawn). `kind`:

- `line`, `area`, `bar`, `sparkline`: `{"labels": […], "series": [{"name", "values": [1, null, 3], "color"}]}`, with `subtitle`, `unit`, `curve` (`straight` or `step`; smooth if missing), `markers`, `stacked`, `horizontal` and `target` (`{"value", "label"}` or a number).
- `pie`, `donut`: `{"slices": [{"label", "value"}]}`.
- `scatter`: `{"series": [{"name", "points": [[x, y, "name"]]}], "xunit"}`.
- `stat`: `{"value", "delta", "caption", "better": "down", "series": [{"values"}]}`. `better: down` says that going down is good.
- `stats`: `{"items": [{"label", "value", "unit", "delta", "caption"}]}`.

Rules:

- A missing value (`null`) is a gap: the line breaks and so does the area. It is never joined and never counts as zero.
- What can be fixed is forgiven: numbers in quotes ("1.200 €", "12 %"), similar field names, lists of different lengths. What cannot shows the reason and its code.
- From seven slices on, the smallest ones are merged into "Others (n)", in grey, and can still be seen. Colours do not repeat.
- Thin bars with a rounded end; hairline grid; zero is marked when there are negatives.
- One series has no legend; several do. On the computer, pressing one removes it or brings it back. On the phone, tapping it leaves it alone.
- Money is always written the same way, with the symbol where it belongs and without decimals that add nothing.
- The meter in a table only appears in progress or score columns, never for just any percentage. Tapping a header sorts.
- Every chart offers to see its data as a table, copy it and save the chart as an image.

## `weather` on the desktop

The chat keeps the conditions from the moment they were looked up. Opening it again still shows the same observation. Check the data in a weather source and link to it right after the block.

The card needs the place (`location`), the temperature as a number (`temp`), the unit (`unit`, C or F) and the description (`condition`). If the local time is known, include it with the time zone in `as_of`. It also accepts `icon`, `min`, `max` and up to seven entries in `daily`.

Each entry has `day` and at least one of the keys `min`, `max` or `condition`. Temperatures share the unit. The range bar only appears if both ends are known. The optional icon is one of `sun`, `moon`, `partly_cloudy`, `cloud`, `rain`, `storm`, `snow`, `fog` and `wind`. If the phenomenon is unknown, a thermometer is shown.

## `mermaid`: a process or a conversation

Only `flowchart` and `sequenceDiagram`. The `crates/diagram` crate lays out everything. The phone asks for it over the link with `{"op": "diagram", "text": …}`, which returns boxes, lines and texts with their places (`bruh_diagram::Drawing`), or nothing, and then the code is shown. The text is 13 points.

## `places`: places on a map

```json
{"title": "Cevicherias in Barranco", "places": [
  {"name": "Canta Rana", "lat": -12.148, "lon": -77.021, "address": "Génova 101", "category": "restaurant",
   "rating": 4.5, "reviews": 2100, "price": "$$", "hours": "Open until 17:00", "phone": "+51 1 2477274",
   "url": "https://…", "image": "https://…", "note": "Order the mixed ceviche"}]}
```

Only `name` is required. Without `lat` and `lon` a place appears in the list and not on the map. `category`: restaurant, cafe, bar, hotel, shop, museum, park, beach, health, transport, other. Pins are numbered like the list; pointing at one highlights the other. Each place offers Directions, Call and Website, if there is something to do it with. `from` (`{"name", "lat", "lon"}`) is where you start and `by` (`walk` or `drive`) is how.

The map grows in place and opens in the installed maps app.

## Where the user is

The `my_location` tool asks the system, with permission, and only when a task needs it. If the last message in that conversation came from a phone, that phone answers:

1. The computer puts `locate: {id, talk}` in `State` and repeats it until it has an answer (40 s at most).
2. The phone that wrote in that conversation, and only that one, asks for its permission and replies `Ask::Here {id, lat, lon, accuracy, refused}` once per `id`. The others do nothing.
3. `Ask::Here` is only understood by a computer of level 5 or higher.

It is not saved anywhere.

## `cards`: results to compare at a glance

```json
{"title": "Laptops", "cards": [
  {"title": "Air 13", "subtitle": "Apple", "image": "https://…", "price": "1.199 €", "before": "1.299 €", "rating": 4.7,
   "badge": "Best battery", "facts": [["Weight", "1.24 kg"], ["Battery", "18 h"]], "url": "https://…"}]}
```

Only `title` is required. They sit in a row and scroll sideways.

## `timeline`: an itinerary or some steps with times

```json
{"title": "Saturday in Cusco", "steps": [
  {"time": "09:00", "title": "Plaza de Armas", "detail": "Half an hour", "lat": -13.516, "lon": -71.978, "done": false}]}
```

## `ask`: a question answered by tapping

```json
{"title": "To narrow it down", "fields": [
  {"id": "area", "label": "Which area?", "kind": "one", "options": [
    {"label": "Barranco", "detail": "Bars and old houses, near the sea"}, {"label": "Miraflores", "detail": "The easiest to reach on foot"}]},
  {"id": "taste", "label": "What do you like?", "kind": "many", "options": ["Ceviche", "Grill"]},
  {"id": "limit", "label": "How much per person at most?", "kind": "range", "min": 20, "max": 200, "step": 10, "unit": "S/", "value": 80}],
 "send": "Search"}
```

`kind`: one, many, range or text. An option is a string or `{"label", "detail"}`; the second says what choosing it means.

One question is shown at a time, with numbered options and "Another answer" at the end. With the keyboard: numbers choose, arrows move and Enter continues. The last button sends the answer without touching what you have half written in the field, and the card folds into a summary that can be opened again.

What is sent (`Ask::compose` in `crates/core/src/ui.rs`): for a single question, the label and the answer; for several, one per line. A label that ends in a question mark gives `Which area? Barranco`, and one that does not gives `Area: Barranco`. There is no final full stop, and what was left blank is not said. `Ask::heard` reads it back, also what was sent in the earlier format.

## Citations of a document

They are normal Markdown links: `[p. 12](file:///path/report.pdf#page=12&find=exact%20text)`, and in a spreadsheet `[Sales!B7](file:///path/figures.xlsx#sheet=Sales&cell=B7)`. They are drawn as a small chip. On the computer they open the document beside the chat, at that page and with the text highlighted. On the phone they only say where it comes from.

## The plan

In "Plan first", the model first asks what only the user can decide and then hands over the plan. It is not a JSON block:

- Claude hands it over with `ExitPlanMode` and Grok with `exit_plan_mode` (request `_x.ai/exit_plan_mode`, with `planContent`). Bruh saves it and ends the turn without saying yes or no.
- The others write it between a `<plan>` line and a `</plan>` line. If they forget the marks, a reply with two or more numbered steps will do.
- It is saved in `Item.proposal`, and `text` ends with it: whatever does not know about plans, such as the phone, reads it just the same.
- Without a plan there is no button. Announcing that one will be made does not count.
- Grok's questions arrive through `_x.ai/ask_user_question` and appear in the same card as Claude's.
- Grok remembers in its session that it was planning: when it continues outside "Plan first", Bruh requests `session/set_mode` to `default`.
