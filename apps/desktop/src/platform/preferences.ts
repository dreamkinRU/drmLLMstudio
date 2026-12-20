export function readLocalPreference(key:string, fallback:string):string {
  try {return window.localStorage.getItem("drmLLMstudio."+key)||fallback;}
  catch {return fallback;}
}
export function saveLocalPreference(key:string,value:string):void {
  try {window.localStorage.setItem("drmLLMstudio."+key,value);}
  catch {/* A denied WebView storage must never block local inference. */}
}
