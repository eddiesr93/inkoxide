declare module '*.vue' {
  import type { DefineComponent } from 'vue';

  const component: DefineComponent;
  export default component;
}

declare module '*.svelte' {
  import type { Component } from 'svelte';

  // oxlint-disable-next-line typescript/no-explicit-any -- whatever props the component takes.
  const component: Component<any>;
  export default component;
}
