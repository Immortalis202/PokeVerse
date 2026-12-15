$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$server = Join-Path $root 'pokeverse-server.exe'
$catalog = Join-Path $root 'resources\catalog.db'
$data = Join-Path $root 'local-campaign'
$client = Join-Path $root 'pokeverse.exe'
$address = '127.0.0.1:39231'
try {
    $probe = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 39231)
    try { $probe.Start() } finally { $probe.Stop() }
    New-Item -ItemType Directory -Force -Path (Join-Path $root 'portable-data') | Out-Null
    $list = & $server list-campaigns --data-dir $data --catalog $catalog 2>&1
    if ($LASTEXITCODE -ne 0) { throw ($list -join "`n") }
    if (($list -join "`n") -notmatch '(?m)^campaign\s+') {
        $created = & $server create-campaign 'Offline review' --data-dir $data --catalog $catalog 2>&1
        if ($LASTEXITCODE -ne 0) { throw ($created -join "`n") }
        $list = & $server list-campaigns --data-dir $data --catalog $catalog 2>&1
        if ($LASTEXITCODE -ne 0) { throw ($list -join "`n") }
    }
    $joined = $list -join "`n"
    if ($joined -notmatch '(?m)^campaign\s+(\S+)') { throw 'Could not find the offline campaign.' }
    $campaign = $Matches[1]
    if ($joined -notmatch '(?m)^token\s+(\S+)') { throw 'Could not find the campaign invitation.' }
    $token = $Matches[1]
    if ($joined -match '(?m)^member\s+(\S+)' -and $joined -match '(?m)^gm\s+\(server: no GM appointed\)') {
        $null = $joined -match '(?m)^member\s+(\S+)'
        $player = $Matches[1]
        $result = & $server assign-gm $campaign $player --data-dir $data --catalog $catalog 2>&1
        if ($LASTEXITCODE -ne 0) { throw ($result -join "`n") }
        [System.Windows.Forms.MessageBox]::Show('Your local account is now the GM. Open the campaign from Room.', 'PokeVerse offline review') | Out-Null
    } elseif ($joined -notmatch '(?m)^member\s+') {
        [System.Windows.Forms.Clipboard]::SetText($token)
        [System.Windows.Forms.MessageBox]::Show("First-time setup: in the app, join the room at ws://${address}/room and paste the invitation already copied to your clipboard.`n`nAfter joining, close the app and start this launcher again. It will appoint your account as GM.", 'PokeVerse offline review') | Out-Null
    }
    $process = Start-Process -FilePath $server -ArgumentList @('serve','--listen',$address,'--data-dir',('"' + $data + '"'),'--catalog',('"' + $catalog + '"')) -WindowStyle Hidden -PassThru
    try {
        Start-Sleep -Seconds 2
        if ($process.HasExited) { throw 'The local campaign service failed to start. Check whether port 39231 is already in use.' }
        $app = Start-Process -FilePath $client -WorkingDirectory $root -PassThru
        $app.WaitForExit()
    } finally {
        if ($process -and -not $process.HasExited) { Stop-Process -Id $process.Id }
    }
} catch {
    [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, 'PokeVerse offline review', 'OK', 'Error') | Out-Null
    exit 1
}
