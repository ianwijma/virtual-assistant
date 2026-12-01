// Every icon is Phosphor, outlined (the "regular" weight).
// Wrap the app in <HeemIconProvider>. Icons then take their size from the
// tokens (--icon, or --icon-sm with `small`) and their colour from the text.
import { IconContext, type IconProps } from "@phosphor-icons/react";
import { createElement, type ReactNode } from "react";

// All Phosphor icons, by name. Only the ones that are used end up in a build.
export * from "@phosphor-icons/react";

export function HeemIconProvider(props: {
  small?: boolean;
  children?: ReactNode;
}) {
  const size = props.small ? "var(--icon-sm)" : "var(--icon)";
  const value: IconProps = {
    weight: "regular",
    color: "currentColor",
    style: { width: size, height: size },
  };
  return createElement(IconContext.Provider, { value }, props.children);
}
