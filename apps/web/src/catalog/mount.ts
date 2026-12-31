import type { Values } from './choices';

type Mount = (host: HTMLElement, initial?: Values) => { update(options: Values): void; destroy(): void };
const cores = import.meta.glob<{ mount: Mount }>('./core/*.ts');

/** The one that puts a component in a host. Each comes by itself, with the ones it is made of. */
export const load = async (slug: string) => (await cores['./core/' + slug + '-core.ts']()).mount;
