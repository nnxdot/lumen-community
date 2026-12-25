// Round 18, lane picker: one name for a model everywhere (Sam's 02: "claude-opus-5-5 · High" is "Opus 5.5 High").
import { describe, expect, it } from 'vitest';
import { modelWords, nameModel, tidyId } from '../src/lib/model-name';

describe('nameModel', () => {
  it("names Claude's own ids by family and version", () => {
    expect(nameModel('claude-opus-5-5')).toBe('Opus 5.5');
    expect(nameModel('claude-sonnet-5-5-20261101')).toBe('Sonnet 5.5');
    expect(nameModel('claude-3-5-sonnet')).toBe('Sonnet 3.5');
    expect(nameModel('claude-haiku-5')).toBe('Haiku 5');
    expect(nameModel('opus-5-5')).toBe('Opus 5.5');
    expect(nameModel('opus')).toBe('Opus');
    expect(nameModel('claude-opus-5-5[1m]')).toBe('Opus 5.5');
  });
  it('keeps the maker in a list of many makers', () => {
    expect(tidyId('anthropic/claude-haiku-5-5')).toBe('Claude Haiku 5.5');
  });
  it("names others' ids as their makers write them", () => {
    expect(nameModel('gpt-5-6-sol')).toBe('GPT-5.6 Sol');
    expect(nameModel('gemini-4-neon')).toBe('Gemini 4 Neon');
    expect(nameModel('glm-5.4')).toBe('GLM-5.4');
    expect(nameModel('zhipu/glm-5-4')).toBe('GLM-5.4');
    expect(nameModel('deepseek-v4')).toBe('DeepSeek V4');
    expect(nameModel('moonshot/kimi-k3')).toBe('Kimi K3');
  });
  it("takes the agent's own name where its list has the model", () => {
    const list = [{ id: 'k3', name: 'Kimi K3 Turbo' }] as never;
    expect(nameModel('k3', list)).toBe('Kimi K3 Turbo');
    expect(nameModel('claude-opus-5-5', list)).toBe('Opus 5.5');
  });
  it('reads model and effort with no dot between', () => {
    expect(modelWords('Opus 5.5', 'high')).toBe('Opus 5.5 High');
    expect(modelWords('Opus 5.5', undefined)).toBe('Opus 5.5');
    expect(modelWords(undefined, 'high')).toBe('High');
  });
});
