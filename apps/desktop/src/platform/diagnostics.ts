import { invoke } from "@tauri-apps/api/core";


export type Status = { state: string; modelRequired: boolean; inferenceAvailable: boolean; appVersion?:string|null; releaseTag?:string|null; updateResult?:string|null };
type Gpu = { name: string; dedicatedBytes: string | null; software: boolean };
export type Hardware = { cpu: string | null; logicalCpus: number | null; ramTotalBytes: string | null; ramAvailableBytes: string | null; gpus: Gpu[] | null; os: string | null; architecture: string };

export const readStatus = () => invoke<Status>("read_status");
export const readHardware = () => invoke<Hardware>("read_hardware");
