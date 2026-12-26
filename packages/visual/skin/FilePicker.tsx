import React from "react";
import type { ChangeEvent } from "react";
import "./FilePicker.css";

export function FilePicker({ label, accept, onChange }: {
  label: string;
  accept: string;
  onChange: (event: ChangeEvent<HTMLInputElement>) => void;
}) {
  return <label className="skin-file-picker"><span>{label}</span>
    <input className="skin-file-picker-input" type="file" accept={accept} onChange={onChange}/>
  </label>;
}
