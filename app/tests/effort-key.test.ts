// Round 15 (lane keys): the message box's effort key (src/lib/screens/compose/effort-key.ts): which levels it offers,
// what a change of model keeps, and how many bars a level lights.
import { describe, expect, it } from 'vitest';
import type { Agent } from '../src/lib/protocol/types';
import { barsLit, effortLevels, keptEffort } from '../src/lib/screens/compose/effort-key';

const agent = (over: Partial<Agent>) => ({ id: 'a', name: 'A', models: [], efforts: ['low', 'medium', 'high'], ...over }) as unknown as Agent;

describe('effortLevels', () => {
  it("offers the agent's levels, or the model's own where it has them", () => {
    const a = agent({ models: [{ id: 'm1', name: 'M1' }, { id: 'm2', name: 'M2', efforts: ['high', 'max'] }, { id: 'm3', name: 'M3', efforts: [] }] as Agent['models'] });
    expect(effortLevels(a, 'm1')).toEqual(['low', 'medium', 'high']);
    expect(effortLevels(a, 'm2')).toEqual(['high', 'max']);
    expect(effortLevels(a, 'm3')).toEqual([]);
  });
  it("takes the agent's default model where the thread names none", () => {
    const a = agent({ defaultModel: 'm2', models: [{ id: 'm2', name: 'M2', efforts: ['high', 'max'] }] as Agent['models'] });
    expect(effortLevels(a)).toEqual(['high', 'max']);
  });
  it('offers nothing for an agent with no effort setting, or none at all', () => {
    expect(effortLevels(agent({ can: ['files', 'tools'] }))).toEqual([]);
    expect(effortLevels(agent({ can: ['effort'] }))).toEqual(['low', 'medium', 'high']);
    expect(effortLevels(undefined)).toEqual([]);
  });
});

describe('keptEffort', () => {
  it('keeps a level the new model has, and changes nothing with no level chosen', () => {
    expect(keptEffort('high', ['low', 'medium', 'high'], ['high', 'max'])).toBeUndefined();
    expect(keptEffort(undefined, ['low'], ['high'])).toBeUndefined();
  });
  it("takes the nearest where the new model lacks it, the cheaper of two as near", () => {
    expect(keptEffort('medium', ['low', 'medium', 'high'], ['high', 'max'])).toBe('high');
    expect(keptEffort('max', ['low', 'medium', 'high', 'max'], ['low', 'medium', 'high'])).toBe('high');
    expect(keptEffort('low', ['low', 'medium', 'high'], ['high', 'max'])).toBe('high');
    expect(keptEffort('minimal', ['off', 'minimal', 'low', 'medium', 'high', 'xhigh'], ['low', 'medium', 'high'])).toBe('low');
    expect(keptEffort('xhigh', ['low', 'medium', 'high', 'xhigh'], ['high', 'max'])).toBe('high');
  });
  it('places names it does not know by where they stand in their own list', () => {
    expect(keptEffort('turbo', ['eco', 'turbo'], ['low', 'medium', 'high'])).toBe('high');
    expect(keptEffort('eco', ['eco', 'turbo'], ['low', 'medium', 'high'])).toBe('low');
  });
  it("clears it where the new model has no levels", () => {
    expect(keptEffort('high', ['low', 'high'], [])).toBe('');
  });
});

describe('barsLit', () => {
  it('lights one to three bars by where the level stands, none for the default', () => {
    expect(barsLit(undefined, ['low', 'medium', 'high'])).toBe(0);
    expect(barsLit('low', ['low', 'medium', 'high'])).toBe(1);
    expect(barsLit('medium', ['low', 'medium', 'high'])).toBe(2);
    expect(barsLit('high', ['low', 'medium', 'high'])).toBe(3);
    expect(barsLit('high', ['high', 'max'])).toBe(1);
    expect(barsLit('max', ['high', 'max'])).toBe(3);
    expect(barsLit('off', ['off', 'minimal', 'low', 'medium', 'high', 'xhigh'])).toBe(1);
    expect(barsLit('xhigh', ['off', 'minimal', 'low', 'medium', 'high', 'xhigh'])).toBe(3);
    expect(barsLit('gone', ['low'])).toBe(0);
  });
});
