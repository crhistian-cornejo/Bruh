// Who works in the made up world. Apart from the rest of it: the foot of every page shows some of them, and nothing else of `data.js`.
/** The colour behind each face, by its tone. */
export const TONES = ['#3b8cff', '#ff8a3c', '#33e07a', '#ff4d9d', '#8b4dff', '#16c3b5', '#f4b72f', '#ff5a5f', '#5a6bff', '#b04dff'];

export const agents = [
  { id: 'coder', name: 'Coder', tone: 0, model: 'Opus 5.6', effort: 'High', role: 'Builds features and fixes bugs.', last: 'The change is on the branch audio-ramp' },
  { id: 'designer', name: 'Designer', tone: 1, model: 'Sonnet 5.6', role: 'Shapes screens and keeps them consistent.', last: 'I have the three drawn in the canvas' },
  { id: 'reviewer', name: 'Reviewer', tone: 2, model: 'GPT-6.3 Astra', effort: 'Medium', role: 'Reads every change before it is merged.', news: 1, last: 'One fix, then I would merge it' },
  { id: 'scout', name: 'Scout', tone: 3, model: 'Gemini 4 Pro', role: 'Looks things up in the code and the web.', last: 'Three places use the old endpoint' },
  { id: 'tester', name: 'Tester', tone: 4, model: 'Haiku 5.5', role: 'Runs the tests and says what fails.', last: '214 tests pass, in 48 seconds' },
];
