/** react-reconciler for React 18, by its alias in package.json. It has no types of its own. */
declare module 'react-reconciler-18' {
  const Reconciler: (hostConfig: object) => {
    createContainer(container: object, ...options: unknown[]): unknown;
    updateContainer(element: unknown, root: unknown, parent: null, callback: null): void;
    flushSync(run: () => void): void;
  };
  export default Reconciler;
}
