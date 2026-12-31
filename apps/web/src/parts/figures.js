import { chart } from '../app/figures.js';
import { PLOTS } from '../app/plots.js';

export default function (el) {
  chart(el.querySelector('.plot'), { ...PLOTS['week-days'], tall: 94 });
}
