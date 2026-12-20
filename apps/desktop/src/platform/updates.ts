export type UpdateResult = { status:string; message:string; version:string|null; downloadBytes?:number|null };
export type PreviewRelease = { tag:string; name:string; publishedAt:string; prerelease:boolean };
const updateSize=(bytes:number|null|undefined)=>bytes==null?"объём неизвестен":bytes<1024?`${bytes} Б`:bytes<1048576?`${(bytes/1024).toFixed(1)} КиБ`:`${(bytes/1048576).toFixed(1)} МиБ`;
export const updateLabel=(result:UpdateResult)=>`${result.version??"Preview"} · ${updateSize(result.downloadBytes)}`;
