# Development-only Windows desktop SAPI candidate. Input JSON via UTF-8 stdin.
# No packages, network calls, file output, SSML, or automatic voice installation.
param([ValidateSet('list','synthesize','play')][string]$Mode = 'list')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$synth = $null
$wave = $null
try {
    [Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    Add-Type -AssemblyName System.Speech
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $voices = @($synth.GetInstalledVoices() | Where-Object {
        $_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -in @('ru','en')
    })
    if ($Mode -eq 'list') {
        $items = @($voices | ForEach-Object {
            @{ name = $_.VoiceInfo.Name; culture = $_.VoiceInfo.Culture.Name;
                language = $_.VoiceInfo.Culture.TwoLetterISOLanguageName }
        })
        [Console]::Out.Write((ConvertTo-Json -InputObject $items -Compress -Depth 3))
    } else {
        $buffer = New-Object char[] 8193
        $total = 0
        while ($total -lt $buffer.Length) {
            $count = [Console]::In.Read($buffer, $total, $buffer.Length - $total)
            if ($count -eq 0) { break }
            $total += $count
        }
        if ($total -eq 0 -or $total -gt 8192) { throw 'request size' }
        $json = -join $buffer[0..($total - 1)]
        $request = ConvertFrom-Json -InputObject $json
        if ($request.language -notin @('ru','en') -or
            $request.text -isnot [string] -or [string]::IsNullOrWhiteSpace($request.text) -or
            $request.text.Length -gt 600 -or $request.voice -isnot [string] -or
            $request.voice.Length -gt 256 -or ($request.rate -isnot [int] -and $request.rate -isnot [long]) -or
            $request.rate -lt -5 -or $request.rate -gt 5 -or
            ($request.volume -isnot [int] -and $request.volume -isnot [long]) -or $request.volume -lt 0 -or $request.volume -gt 100) {
            throw 'request invalid'
        }
        $matched = @($voices | Where-Object {
            $_.VoiceInfo.Name -ceq $request.voice -and
            $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $request.language
        })
        if ($matched.Count -ne 1) { throw 'voice unavailable' }
        $synth.SelectVoice($matched[0].VoiceInfo.Name)
        if ($synth.Voice.Name -cne $request.voice -or
            $synth.Voice.Culture.TwoLetterISOLanguageName -ne $request.language) {
            throw 'voice mismatch'
        }
        $synth.Rate = $request.rate
        $synth.Volume = $request.volume
        if ($Mode -eq 'synthesize') {
            $wave = New-Object System.IO.MemoryStream
            # Voice-native WAV; Node validates RIFF and PCM format before use.
            $synth.SetOutputToWaveStream($wave)
            $synth.Speak([string]$request.text)
            $synth.SetOutputToNull()
            $bytes = $wave.ToArray()
            if ($bytes.Length -lt 44 -or $bytes.Length -gt 16777216) { throw 'audio size' }
            $out = [Console]::OpenStandardOutput()
            $out.Write($bytes, 0, $bytes.Length)
            $out.Flush()
            [Array]::Clear($bytes, 0, $bytes.Length)
        } else {
            $synth.SetOutputToDefaultAudioDevice()
            $synth.Speak([string]$request.text)
            [Console]::Out.Write('{"state":"completed"}')
        }
    }
} catch {
    [Console]::Error.WriteLine('TTS candidate failed; check local installed voice and output device.')
    exit 1
} finally {
    if ($null -ne $synth) { $synth.Dispose() }
    if ($null -ne $wave) { $wave.Dispose() }
}
