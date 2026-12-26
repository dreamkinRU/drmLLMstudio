export type UpdateResult = { status:string; message:string; version:string|null; downloadBytes?:number|null; downloadedBytes?:number|null; downloadedFiles?:number|null; downloadedFileNames?:string[]|null; reusedFiles?:number|null; removedFiles?:number|null };
export type PreviewRelease = { tag:string; name:string; publishedAt:string; prerelease:boolean };
const updateSize=(bytes:number|null|undefined)=>bytes==null?"объём неизвестен":bytes<1024?`${bytes} Б`:bytes<1048576?`${(bytes/1024).toFixed(1)} КиБ`:`${(bytes/1048576).toFixed(1)} МиБ`;
export const previewPublishedLabel=(value:string)=>{
  const date=new Date(value);
  if(!Number.isFinite(date.getTime()))return "Дата неизвестна";
  const pad=(n:number)=>String(n).padStart(2,"0");
  return `${date.getFullYear()}-${pad(date.getMonth()+1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
};
export const installedBuildLabel=(tag:string|null|undefined, version:string|null|undefined)=>tag??(version?`v${version} · сборка не определена`:"—");
export const updateLabel=(result:UpdateResult)=>`${result.version??"Preview"} · ${result.removedFiles && result.downloadBytes===0 ? "очистка Runtime, без загрузки" : updateSize(result.downloadBytes)}`;
