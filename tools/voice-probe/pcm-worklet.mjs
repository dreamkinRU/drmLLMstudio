// AudioContext must be exactly 16 kHz. Produce 20ms mono PCM16LE frames.
class VoicePcm extends AudioWorkletProcessor {
  constructor() {super();this.frame = new Int16Array(320);this.offset=0;}
  process(inputs) {
    const channels=inputs[0];
    if (!channels?.length) return true;
    for(let i=0;i<channels[0].length;i++){
      let sample=0;for(const c of channels) sample+=c[i];sample=Math.max(-1,Math.min(1,sample/channels.length));
      this.frame[this.offset++]=Math.round(sample<0?sample*32768:sample*32767);
      if(this.offset===320){
        const bytes=new ArrayBuffer(640),view=new DataView(bytes);
        for(let j=0;j<320;j++)view.setInt16(j*2,this.frame[j],true);
        this.port.postMessage(bytes,[bytes]);this.offset=0;
      }
    }
    return true;
  }
}
registerProcessor('voice-pcm',VoicePcm);
