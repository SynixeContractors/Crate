#include "script_component.hpp"

if !(isMultiplayer) exitWith {};

addMissionEventHandler ["ExtensionCallback", {
    params ["_name", "_func", "_data"];
    if (_name != "crate:global") exitWith {};
    switch (_func) do {
        case "brodsky_say": {
            GVAR(brodskyChat) radioChannelAdd allPlayers;
            [{
                [QGVAR(brodskySay), parseSimpleArray _this] call CBA_fnc_globalEvent;
            }, _data, 1] call CBA_fnc_waitAndExecute;
        };
        case "paid": {
            (parseSimpleArray _data) params ["_contractors", "_text"];
            private _paid = allPlayers select {
                (_x getVariable [QEGVAR(discord,id), ""]) in _contractors
            };
            if (_paid isEqualTo []) exitWith {};
            GVAR(brodskyChat) radioChannelAdd _paid;
            {
                [QGVAR(brodskySay), [_text], _x] call CBA_fnc_targetEvent;
            } forEach _paid;
        };
    };
}];

GVAR(brodskyChat) = radioChannelCreate [
    [1.0, 0.84, 0.19, 0.8],
    "Brodsky",
    "Brodsky",
    [player]
];
publicVariable QGVAR(brodskyChat);
