# UIA may keep reporting Edit.HasKeyboardFocus after WebView loses document
# focus. The passive Keys marker also checks document.hasFocus/activeElement.
function Set-CidrInput($Field, [string]$Value, [int]$Round) {
    $Field.GetCurrentPattern($valuePattern).SetValue($Value)
    # The error handler has already restored focus for the second round.
    # Do not ask the accessibility provider to focus an already focused edit.
    if ($Round -eq 1 -and !$Field.Current.HasKeyboardFocus) { $Field.SetFocus() }
}

function Test-CidrKeyTarget([string]$Key, [int]$Round, [string]$Value) {
    if ($Key -eq 'Tab') {
        $field = Find-Control 'Address and prefix' Edit
        if (!$field -or !$field.Current.HasKeyboardFocus -or
            $field.GetCurrentPattern($valuePattern).Current.Value -ne $Value) { return $false }
        if ($Round -eq 1) { return [bool](Find-Control 'Keys:input:none:none' Text) }
        # The error handler may restore focus before or after Enter keyup.
        return (Find-Control 'Keys:input:enter-button:enter-button' Text) -or
            (Find-Control 'Keys:input:enter-button:enter-input' Text)
    }
    if ($Key -eq 'Enter') {
        $button = Find-Control 'Calculate' Button
        return $button -and $button.Current.HasKeyboardFocus -and
            (Find-Control 'Keys:button:tab-input:tab-button' Text)
    }
    throw "Unexpected keyboard test key $Key"
}
