'use client';

import { useEffect, useRef } from 'react';
import { mount, type Options } from './streaming-text-core';

export default function StreamingText({ options }: { options?: Partial<Options> }) {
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
