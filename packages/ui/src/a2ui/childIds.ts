/** The ids a component refers to as children: a list, a template, or single ids. */
export function childIdsOf(component: Record<string, unknown>): string[] {
  const ids: string[] = [];
  const addId = (value: unknown) => {
    if (typeof value === "string") ids.push(value);
  };
  const { children } = component;
  if (Array.isArray(children)) children.forEach(addId);
  else if (children && typeof children === "object") {
    addId((children as { componentId?: unknown }).componentId);
  }
  // The single child ids of the basic catalog: Card and Button `child`,
  // Modal `trigger` and `content`, and Tabs `tabs[].child`.
  addId(component.child);
  if (component.component === "Modal") {
    addId(component.trigger);
    addId(component.content);
  }
  if (component.component === "Tabs" && Array.isArray(component.tabs)) {
    for (const tab of component.tabs as { child?: unknown }[]) {
      addId(tab?.child);
    }
  }
  return ids;
}
