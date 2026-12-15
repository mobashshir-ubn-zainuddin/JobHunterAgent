# Updates Auth settings only for the JobHunter project named below.
# Read credentials interactively. Do not pass them on the command line.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Sender,
    [ValidatePattern('^[a-z0-9]{20}$')][string]$ProjectRef='pwitxjjznjtrqbipuveg'
)
$ErrorActionPreference='Stop'
if($Sender -notmatch '^[^@\s<>]+@[^@\s<>]+\.[^@\s<>]+$'){throw 'Enter a verified Resend sender email.'}
$endpoint="https://api.supabase.com/v1/projects/$ProjectRef/config/auth"
$management=Read-Host 'Supabase personal access token' -AsSecureString
$resend=Read-Host 'Resend sending API key' -AsSecureString
try {
    $headers=@{Authorization='Bearer '+[System.Net.NetworkCredential]::new('', $management).Password}
    $existing=Invoke-RestMethod -Uri $endpoint -Headers $headers
    $settings=@{
        site_url='http://127.0.0.1:8787/'
        external_email_enabled=$true
        mailer_autoconfirm=$false
        smtp_admin_email=$Sender
        smtp_sender_name='JobHunter'
        smtp_host='smtp.resend.com'
        smtp_port='465'
        smtp_user='resend'
        smtp_pass=[System.Net.NetworkCredential]::new('', $resend).Password
        mailer_subjects_confirmation='Verify your JobHunter email'
        mailer_templates_confirmation_content=(Get-Content -LiteralPath (Join-Path $PSScriptRoot '../supabase/confirmation.html') -Raw)
    }
    if($existing.smtp_host -and $existing.smtp_host -ne 'smtp.resend.com'){
        throw 'A different provider is configured. Review SMTP settings in the Supabase dashboard.'
    }
    $null=Invoke-RestMethod -Method Patch -Uri $endpoint -Headers $headers -ContentType 'application/json' -Body ($settings | ConvertTo-Json)
    $verified=Invoke-RestMethod -Uri $endpoint -Headers $headers
    if($verified.mailer_autoconfirm -ne $false -or $verified.smtp_host -ne 'smtp.resend.com' -or
       $verified.smtp_admin_email -ne $Sender -or $verified.mailer_templates_confirmation_content -notlike '*#confirm=*'){
        throw 'Verification failed.'
    }
    Write-Output 'Supabase saved the Resend and confirmation settings. Delivery still requires a real signup.'
} catch {
    throw 'Auth configuration was not verified. Check the project reference, access token, existing SMTP configuration and sender in Supabase.'
} finally {
    $management.Dispose()
    $resend.Dispose()
    Remove-Variable settings,headers,existing,verified -ErrorAction SilentlyContinue
}
