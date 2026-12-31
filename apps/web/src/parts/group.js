// The cover of a group and who is in it.
import { agents, groups } from '../app/data.js';
import { enliven, face } from '../app/parts.js';
import { trio } from '../app/rooms.js';

export default function (el) {
  const team = groups[0], who = team.who.map((id) => agents.find((a) => a.id === id));
  el.innerHTML = `<div class="cover">${trio(team.who, 62, 'big')}</div><h3>${team.name}</h3><ul>${who.map((a) => `<li>${face(a.tone, 34, { model: a.model })}<span><strong>${a.name}</strong><small>${a.role}</small></span></li>`).join('')}</ul>`; enliven(el);
}
