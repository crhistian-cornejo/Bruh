import { items, registry } from '../../catalog/registry';

export function getStaticPaths() {
  return [
    { params: { name: 'registry' }, props: { data: registry } },
    ...items.map(item => ({ params: { name: item.name },
      props: { data: { $schema: 'https://ui.shadcn.com/schema/registry-item.json', ...item } } })),
  ];
}
export const GET = ({ props }) => Response.json(props.data);
