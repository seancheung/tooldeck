import type { Action, HookHandler } from './types';

const events = [
  ['onOpen', 'open'],
  ['onClose', 'close'],
  ['onReset', 'reset'],
  ['onParamsChange', 'paramsChange'],
] as const;

export interface ActionHook extends HookHandler {
  field: typeof events[number][0];
  event: typeof events[number][1];
  hookIndex: number;
  paramKeys?: string[];
}

export function actionHooks(action?: Action): ActionHook[] {
  const result: ActionHook[] = [];
  for (const [field, event] of events) {
    // Preserve the declaration index before filtering by the changed parameter.
    action?.[field]?.forEach((handler, hookIndex) => result.push({...handler, field, event, hookIndex}));
  }
  return result;
}
