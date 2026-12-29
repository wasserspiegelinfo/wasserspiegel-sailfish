Name:       harbour-wasserspiegel

Summary:    Water level dashboard for PegelOnline stations
Version:    0.11
Release:    1
License:    MIT
URL:        https://github.com/timgluz/wasserspiegel-sailfish
Source0:    %{name}-%{version}.tar.bz2
Requires:   sailfishsilica-qt5 >= 0.10.9
Requires:   libkeepalive
BuildRequires:  pkgconfig(sailfishapp) >= 1.0.2
BuildRequires:  pkgconfig(Qt5Core)
BuildRequires:  pkgconfig(Qt5Qml)
BuildRequires:  pkgconfig(Qt5Quick)
BuildRequires:  pkgconfig(Qt5Concurrent)
BuildRequires:  pkgconfig(Qt5Positioning)
BuildRequires:  desktop-file-utils
# NOTE: the Rust core is prebuilt by 'task engine:rust' (see README.md) -
# qmake links rust/target/aarch64-unknown-linux-gnu/release/libwasserspiegel_core.a

%description
Shows current water levels from the German PEGELONLINE service on an
offline map landing page. Browse measurement stations, follow water level
trends and keep your favourite station on the home screen cover.


%prep
%setup -q -n %{name}-%{version}

%build

%qmake5 

%make_build


%install
%qmake5_install

# qmake is invoked with QMAKE_STRIP=: by the SDK; strip the executable here so
# Harbour/rpmlint does not report an unstripped binary.
%{__strip} --strip-unneeded %{buildroot}%{_bindir}/%{name}

desktop-file-install --delete-original         --dir %{buildroot}%{_datadir}/applications                %{buildroot}%{_datadir}/applications/*.desktop

%files
%defattr(-,root,root,-)
%{_bindir}/%{name}
%{_datadir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/*/apps/%{name}.png

%changelog
* Tue Dec 29 2026 Timo Sulg <timgluz@gmail.com> - 0.11-1
- Search water from the map menu and open River view for any catalog river
- Favorite-first suggested waters with seeded random fillers and live Unicode-aware filtering
- Offline cached catalog support, page-local states, and preserved map/search state on Back
- River view skips negative-km stations without a current reading while keeping valid gauges
* Sun Dec 27 2026 Timo Sulg <timgluz@gmail.com> - 0.10-1
- River view showing one river's stations ordered origin to mouth with compact statuses
- Open River view from map station preview and station dashboard; forced refresh button
- Per-base/exact-request river cache with offline, unknown-water, and error handling
* Sun Dec 27 2026 Timo Sulg <timgluz@gmail.com> - 0.9-1
- Automatic 15-minute cover refresh while the cover is active
- Stale cover activation refreshes immediately and failures keep the last reading
- Safer validated summary/cache commits and Sailfish KeepAlive packaging
* Sun Dec 27 2026 Timo Sulg <timgluz@gmail.com> - 0.8-1
- Move upstream/downstream along the same river from the station dashboard
- Icon-only arrow buttons with offline cached navigation and endpoint/old-server handling
- Normal selection updates saved station, recents, favorites, quick access, and cover
* Fri Dec 25 2026 Timo Sulg <timgluz@gmail.com> - 0.7-1
- Station gauge context with split hero, contextual threshold graph, and vertical gauge staff
- Grouped reference values with metadata, server navigation states, and inline legend
- Cached/offline historical labeling, reset/NOTIFY lifecycle, and German translations
* Fri Dec 25 2026 Timo Sulg <timgluz@gmail.com> - 0.6-1
- Favorite stations with star toggles on dashboard, map preview, and picker
- Favorites page with remove, open, and locate actions
- Favorite stations in map quick access with offline and migration support
- Modern Sailfish-style app icon
- Reliable GPS lookup progress/timeout handling and map menu fixes
* Fri Dec 25 2026 Timo Sulg <timgluz@gmail.com> - 0.5-1
- One-shot GPS nearby-station lookup with top-3 results on map and picker
- Explicit cancel, 15 s deadline, recent-location hint, and combined retry guidance
- Privacy-preserving in-memory location handling with system Positioning permission
* Fri Dec 25 2026 Timo Sulg <timgluz@gmail.com> - 0.4-1
- Map landing page with offline Germany/river map and station trend markers
- Map overview endpoint with reference and 90-day range statuses
- Quick access to recent stations and map-center nearest lookup
- Graceful timeout, offline cache and catalog fallback handling
* Sat Dec 19 2026 Timo Sulg <timgluz@gmail.com> - 0.3-1
- Migrated to the new wasserspiegel.info public API (no API token)
- Automatic legacy station ID migration and improved offline cache
- Fixed live dashboard graph refresh and settings persistence
- Fixed station search focus while typing
* Sat Aug 15 2026 Timo Sulg <timgluz@gmail.com> - 0.2-1
- Recent stations, GPS nearest station, logs page, about page
- Demo data fallback and config-flow improvements
* Sat Aug 15 2026 Timo Sulg <timgluz@gmail.com> - 0.1-1
- Initial release
