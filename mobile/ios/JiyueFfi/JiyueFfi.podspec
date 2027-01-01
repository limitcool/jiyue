Pod::Spec.new do |s|
  s.name             = 'JiyueFfi'
  s.version          = '0.1.0'
  s.summary          = 'Rust FFI static library bridge for Jiyue Mobile on iOS.'
  s.homepage         = 'https://github.com/limitcool/jiyue'
  s.license          = { :type => 'MIT OR Apache-2.0' }
  s.author           = { 'limitcool' => 'initcoool@gmail.com' }
  s.source           = { :path => '.' }

  s.platform         = :ios, '15.0'
  s.static_framework = true
  s.source_files     = 'Classes/**/*.{h,c}'
  s.public_header_files = 'Classes/**/*.h'
  s.vendored_frameworks = 'Frameworks/JiyueFfi.xcframework'

  s.frameworks       = 'Security', 'SystemConfiguration', 'CFNetwork'
  s.libraries        = 'resolv'
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES' }
  s.user_target_xcconfig = {
    'STRIP_STYLE' => 'non-global',
    'OTHER_LDFLAGS' => '$(inherited) -Wl,-export_dynamic -Wl,-u,_jiyue_ffi_keep_alive -Wl,-u,_kJiyueFfiSymbols'
  }
end
