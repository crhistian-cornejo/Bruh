// The thread the page opens with. Its work was going on before anybody came: four agents are at it, one of them needs an answer, and
// what is `past` is already there instead of being written again.
export const OPENING = {
  items: [
    { mine: true, text: 'What is left before Friday?' },
    { model: 'Opus 5.6', did: 'Read the calendar, 14 emails and 6 issues', steps: [['read', 'Calendar, this week'], ['read', '14 emails in Gmail'], ['search', '6 open issues in Orbit']],
      text: 'Four things, and they can all go at the same time:\n\n[[friday]]' },
  ],
  ask: 'Do all four, please',
  script: [
    { do: 'say', past: true, text: 'Each one has its agent. I’ll come to you only when something needs your answer.' },
    { do: 'team', past: true, since: 96, all: [
      { name: 'Coder', tone: 0, model: 'Opus 5.6', work: [['Editing checkout.rs', 'edit', 3.4], ['Running cargo test', 'run', 5.8]] },
      { name: 'Designer', tone: 1, model: 'Sonnet 5.6', work: [['Drawing the cover', 'edit', 7.6]] },
      { name: 'Analyst', tone: 5, model: 'GPT-6.3 Astra', work: [['Reading orders.xlsx', 'read', 2.6], ['Filling launch-numbers.xlsx', 'edit', 4.8]] },
      { name: 'Scout', tone: 3, model: 'Gemini 4 Pro', work: [['Needs your answer', 'wait', {
        title: 'Send the reminder to 42 guests?', reason: 'Scout wrote it from the replies you already have.', detail: 'Gmail · “See you on Friday at 6 pm”',
        yes: ['Sending the reminder', 'run', 2.4], no: ['Leaving it as a draft', 'edit', 1.6] }]] }] },
    { do: 'answer', text: 'All four are ready for Friday:\n\n- **Checkout** takes each payment once, and its 38 tests pass\n- **The cover** is in the canvas, in light and dark\n- **The numbers** are in `launch-numbers.xlsx`\n- **The reminder** went to 42 guests',
      refused: 'Three are ready for Friday, and the fourth waits for you:\n\n- **Checkout** takes each payment once, and its 38 tests pass\n- **The cover** is in the canvas, in light and dark\n- **The numbers** are in `launch-numbers.xlsx`\n- **The reminder** is a draft in Gmail. Nothing was sent' },
  ],
};
