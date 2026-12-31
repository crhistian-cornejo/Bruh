import type { Values } from './components';

type Mount = (host: HTMLElement, initial?: Values) => { update(options: Values): void; destroy(): void };
const cores = import.meta.glob<{ mount: Mount }>('./core/*.ts', { eager: true });

export function mount(host: HTMLElement, options?: Values) {
  return cores['./core/' + host.dataset.slug + '-core.ts'].mount(host, options);
}
