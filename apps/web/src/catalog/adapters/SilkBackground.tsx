'use client';

import { useEffect, useRef } from 'react';
import { mount, type Options } from './silk-background-core';

export default function SilkBackground({ options }: { options?: Partial<Options> }) {
  const host = useRef<HTMLDivElement>(null);
  const instance = useRef<ReturnType<typeof mount> | null>(null);
  useEffect(() => {
    const view = mount(host.current!);
    instance.current = view;
    return () => { view.destroy(); instance.current = null; };
  }, []);
  useEffect(() => { instance.current?.update(options ?? {}); }, [options]);
  return <div ref={host} />;
}
