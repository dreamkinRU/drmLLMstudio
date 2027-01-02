import test from 'node:test';
import assert from 'node:assert/strict';
import { classifyVoiceFailure } from './ptt-diagnostics.mjs';

test('capture failures keep stable actionable categories without leaking sensitive messages', () => {
  const cases = {
    NotAllowedError: 'MIC_PERMISSION_DENIED',
    PermissionDeniedError: 'MIC_PERMISSION_DENIED',
    NotFoundError: 'MIC_DEVICE_NOT_FOUND',
    NotReadableError: 'MIC_DEVICE_BUSY',
    SecurityError: 'MIC_CONTEXT_DENIED',
    OverconstrainedError: 'MIC_CAPTURE_CONSTRAINT',
    AbortError: 'MIC_CAPTURE_ABORTED',
    TypeError: 'MIC_API_UNAVAILABLE',
  };
  for (const [name, code] of Object.entries(cases)) {
    const error = { name, message: 'SECRET_DEVICE_NAME full/file/path and spoken audio' };
    const result = classifyVoiceFailure('capture', error);
    assert.equal(result.code, code);
    assert.equal(result.stage, 'capture');
    assert.match(result.message, new RegExp('\\[' + code + '\\]'));
    assert.doesNotMatch(JSON.stringify(result), /SECRET_DEVICE_NAME|full\/file\/path|spoken audio/);
  }
  assert.equal(classifyVoiceFailure('capture', { name: 'UnknownError' }).code, 'MIC_CAPTURE_FAILED');
  assert.equal(classifyVoiceFailure('capture', null).code, 'MIC_CAPTURE_FAILED');
});

test('audio and local STT stages are distinguished from OS microphone permission', () => {
  const phases = {
    'audio-context': 'MIC_AUDIO_CONTEXT',
    'audio-rate': 'MIC_SAMPLE_RATE',
    worklet: 'MIC_WORKLET',
    engine: 'MIC_STT_ENGINE',
    graph: 'MIC_AUDIO_GRAPH',
    resume: 'MIC_AUDIO_RESUME',
  };
  for (const [stage, code] of Object.entries(phases)) {
    assert.equal(classifyVoiceFailure(stage, {name:'NotAllowedError',message:'secrets'}).code, code);
  }
});
