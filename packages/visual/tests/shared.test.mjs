import test from "node:test";
import assert from "node:assert/strict";
import { contrast, isHexColor, exactKeys } from "../skin/shared.mjs";
import * as engine from "../skin/engine.mjs";
import * as config from "../../../apps/web-lite/config.js";

function legacyLum(s){const c=s.match(/[0-9a-f]{2}/gi).map(x=>parseInt(x,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return c[0]*.2126+c[1]*.7152+c[2]*.0722;}
function legacyContrast(a,b){const x=legacyLum(a),y=legacyLum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05);}
function legacyEngineContrast(a,b){const lum=x=>{const s=x.match(/[0-9a-f]{2}/gi).map(v=>parseInt(v,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return s[0]*.2126+s[1]*.7152+s[2]*.0722};const x=lum(a),y=lum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05)}
function legacyExact(x,keys){return x&&typeof x==='object'&&!Array.isArray(x)&&Object.keys(x).length===keys.length&&keys.every(k=>Object.hasOwn(x,k));}
function legacyValidKeys(x,keys){return !!x&&typeof x==="object"&&!Array.isArray(x)&&Object.keys(x).sort().join("|")===[...keys].sort().join("|");}

function outcome(fn,...args){try{return {value:fn(...args)}}catch(e){return {error:e.name}}}

test("contrast matches WCAG reference values", () => {
  assert.equal(contrast("#ffffff","#000000"), 21);
  assert.equal(contrast("#000000","#ffffff"), 21);
  assert.equal(contrast("#0b1421","#0b1421"), 1);
  assert.equal(contrast("#ffffff","#ffffff"), 1);
});

test("isHexColor accepts only #RRGGBB strings", () => {
  for (const ok of ["#0c101b","#ABCDEF","#aAbBcC","#000000"]) assert.equal(isHexColor(ok), true);
  for (const bad of ["red","#12345","#1234567","123456","#12 456","","#12345678",12,null,undefined,true,{},["#000000"]]) assert.equal(isHexColor(bad), false);
});

test("exactKeys requires the exact own enumerable key set", () => {
  assert.equal(exactKeys({a:1,b:2},["a","b"]), true);
  assert.equal(exactKeys({a:1,b:2},["b","a"]), true);
  assert.equal(exactKeys({a:1},["a","b"]), false);
  assert.equal(exactKeys({a:1,b:2},["a"]), false);
  assert.equal(exactKeys({},[]), true);
  assert.equal(exactKeys({a:1},[]), false);
  assert.equal(exactKeys(null,[]), false);
  assert.equal(exactKeys(undefined,["a"]), false);
  assert.equal(exactKeys([1],["0"]), false);
  assert.equal(exactKeys("ab",["0","1"]), false);
  assert.equal(exactKeys(0,[]), false);
  const nonEnum = {a:1};
  Object.defineProperty(nonEnum,"hidden",{value:1,enumerable:false});
  assert.equal(exactKeys(nonEnum,["a"]), true);
  assert.equal(exactKeys(nonEnum,["a","hidden"]), false);
});

test("shared contrast reproduces both legacy implementations on a color corpus", () => {
  const colors = ["#000000","#ffffff","#0b1421","#e5eef8","#0c101b","#9479ff","#48b7ff","#ABCDEF","#aabbcc","#123","#12345678","0c101b","#gg0000","","#12 456","#12345g",12,null,undefined,{},["#000000"]];
  let compared = 0;
  for (const a of colors) for (const b of colors) {
    for (const legacy of [legacyContrast, legacyEngineContrast]) {
      assert.deepEqual(outcome(contrast,a,b), outcome(legacy,a,b), `contrast(${String(a)},${String(b)})`);
      compared++;
    }
  }
  assert.equal(compared, colors.length*colors.length*2);
});

test("exactKeys reproduces legacy exact and validKeys on an input corpus", () => {
  const inherited = Object.create({inherited:1});
  const nonEnum = {a:1};
  Object.defineProperty(nonEnum,"hidden",{value:1,enumerable:false});
  const cases = [
    [null,["a"]], [undefined,["a"]], [0,["a"]], ["",["a"]], [false,["a"]], [true,[]],
    [{},[]], [{},["a"]], [{a:1},["a"]], [{a:1},["a","b"]], [{a:1},[]],
    [{a:1,b:2},["a","b"]], [{a:1,b:2},["b","a"]], [{a:1,b:2},["a"]], [{a:1,b:2},["a","b","c"]],
    [{a:1,b:2,c:3},["a","b"]], [[1,2],["0","1"]], ["str",["0","1","2"]],
    [inherited,[]], [inherited,["inherited"]], [nonEnum,["a"]], [nonEnum,["a","hidden"]],
  ];
  for (const [x,keys] of cases) {
    assert.equal(exactKeys(x,keys), Boolean(legacyExact(x,keys)), `legacyExact ${JSON.stringify(keys)}`);
    assert.equal(exactKeys(x,keys), legacyValidKeys(x,keys), `legacyValidKeys ${JSON.stringify(keys)}`);
  }
});

test("engine re-exports the shared contrast and validKeys bindings", () => {
  assert.equal(engine.contrast, contrast);
  assert.equal(engine.validKeys, exactKeys);
});

test("web-lite config contrast agrees with the shared implementation", () => {
  for (const [a,b] of [["#0c101b","#eef1fa"],["#9479ff","#161d2e"],["#000000","#ffffff"],["#ABCDEF","#0b1421"]]) {
    assert.equal(config.contrast(a,b), contrast(a,b));
  }
});

test("web-lite validate keeps legacy accept and reject behavior", () => {
  const d = config.defaults();
  const accepted = config.validate(d);
  assert.deepEqual(accepted, d);
  assert.notEqual(accepted, d);
  assert.throws(() => config.validate(null), {message:"Неизвестная схема"});
  assert.throws(() => config.validate({...d,extra:1}), {message:"Неизвестная схема"});
  assert.throws(() => config.validate({...d,schema:2}), {message:"Неизвестная схема"});
  const badHex = config.defaults();
  badHex.skin.colors.accent = "red";
  assert.throws(() => config.validate(badHex), {message:"Некорректный скин"});
  const upperHex = config.defaults();
  upperHex.skin.colors.accent = "#9479FF";
  assert.deepEqual(config.validate(upperHex), upperHex);
  const extraColor = config.defaults();
  extraColor.skin.colors.extra = "#000000";
  assert.throws(() => config.validate(extraColor), {message:"Некорректный скин"});
  const lowText = config.defaults();
  lowText.skin.colors.text = lowText.skin.colors.bg;
  assert.throws(() => config.validate(lowText), {message:"Контраст text/bg ниже 4.5:1"});
  const lowAccent = config.defaults();
  lowAccent.skin.colors.accent = lowAccent.skin.colors.bg;
  assert.throws(() => config.validate(lowAccent), {message:"Контраст акцента/bg ниже 3:1"});
  const badRange = config.defaults();
  badRange.skin.radius = 25;
  assert.throws(() => config.validate(badRange), {message:"Некорректный скин"});
  const badOrder = config.defaults();
  badOrder.workspace.order = ["hero","hero","quick","log"];
  assert.throws(() => config.validate(badOrder), {message:"Некорректная компоновка"});
  const badPlugins = config.defaults();
  badPlugins.plugins.storage = 1;
  assert.throws(() => config.validate(badPlugins), {message:"Некорректная политика"});
});

test("web-lite drmskin import and export keep legacy behavior", () => {
  const d = config.defaults();
  const exported = config.skinExport(d);
  assert.deepEqual(exported, {kind:"drmskin",schema:1,skin:d.skin});
  assert.deepEqual(config.imported(exported, d), d);
  assert.throws(() => config.imported({...exported,schema:2}, d), {message:"Неизвестная схема скина"});
  const badSkin = config.defaults();
  badSkin.skin.colors.border = "red";
  assert.throws(() => config.imported({kind:"drmskin",schema:1,skin:badSkin.skin}, d), {message:"Некорректный скин"});
});

test("validateSkin keeps legacy accept and reject behavior", () => {
  const skin = {name:"Industrial Glass",scheme:"industrial",palette:{bg:"#0b1421",panel:"#142235",text:"#e5eef8",muted:"#a8bbce",accent:"#48b7ff",ok:"#63dcb0",warn:"#ffca72",error:"#ff9a9a"},font:"system",fontSize:16,density:"comfortable",motion:false};
  assert.deepEqual(engine.validateSkin(skin), skin);
  assert.throws(() => engine.validateSkin(null), {message:"Некорректная схема скина"});
  assert.throws(() => engine.validateSkin({...skin,extra:1}), {message:"Некорректная схема скина"});
  assert.throws(() => engine.validateSkin({...skin,fontSize:11}), {message:"Недопустимый параметр скина"});
  assert.throws(() => engine.validateSkin({...skin,scheme:"other"}), {message:"Недопустимый параметр скина"});
  assert.throws(() => engine.validateSkin({...skin,palette:{...skin.palette,bg:"red"}}), {message:"Палитра: только HEX #RRGGBB"});
  assert.throws(() => engine.validateSkin({...skin,palette:{...skin.palette,extra:"#000000"}}), {message:"Палитра: только HEX #RRGGBB"});
  const upper = {...skin,palette:{...skin.palette,accent:"#48B7FF"}};
  assert.deepEqual(engine.validateSkin(upper), upper);
  assert.deepEqual(engine.presetSkin(skin,"minimal").palette, engine.presetSkin(skin,"minimal").palette);
  assert.throws(() => engine.presetSkin(skin,"constructor"), {message:"Unknown preset"});
});
