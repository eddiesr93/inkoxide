import { createContext, type Context } from 'react';

/**
 * A context of React's, or an error that says what to set when `react` is the one of server
 * components, which has none: a bundler put this package in a route handler's bundle.
 */
export function contextOf<T>(initial: T): Context<T> {
  if (typeof createContext !== 'function') {
    throw new Error(
      "@inkoxide/react cannot run in the bundle of a server component or a route handler: React has no contexts there. In Next.js, add serverExternalPackages: ['@inkoxide/react'] to next.config.",
    );
  }
  return createContext(initial);
}
