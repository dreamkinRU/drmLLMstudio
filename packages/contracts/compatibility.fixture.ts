// Type-check the actual Rust-generated bindings, not a handwritten replacement.
import type { OperationRequest, Delta, Snapshot, HistoryEntry } from "./enums.generated";

export const request: OperationRequest = {
    contractVersion: "0.2",
    operationId: "op-1",
    request: {
        command: "inference.load",
        params: {
            artifactId: "artifact-1",
            engineBuildId: "engine-1",
            profileId: "profile-1",
            planRevision: "rev-1",
        },
    },
};

export const delta: Delta = {
    generationId: "g1",
    streamEpoch: "e1",
    seq: "9007199254740993",
    appendUtf8: "test",
};

export const snapshot: Snapshot = {
    generationId: "g1",
    streamEpoch: "e1",
    throughSeq: "2",
    persistedThroughSeq: "1",
    text: "test",
    status: "streaming",
    revision: "r1",
};

// @ts-expect-error - no untyped execution escape hatch
export const invalidCommand: OperationRequest = { contractVersion: "0.2", operationId: "bad", request: { command: "system.exec" } };
// @ts-expect-error - sequences are exact decimal strings, never JS numbers
export const invalidDelta: Delta = { ...delta, seq: 9007199254740992 };

export const createSession: OperationRequest = {
    contractVersion: "0.2",
    operationId: "create-1",
    request: { command: "sessions.create", params: { sessionId: "s1" } },
};

export const readHistory: OperationRequest = {
    contractVersion: "0.2",
    operationId: "history-1",
    request: { command: "sessions.read_history", params: { sessionId: "s1", limit: 100 } },
};

export const historyEntry: HistoryEntry = {
    generationId: "g1",
    state: "completed",
    persistedSeq: "12",
};
