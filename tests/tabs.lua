-- Actual-editor checks for file focus, tab order, overflow and split panes.
local core=require 'core'
local config=require 'core.config'
local root=core.root_view
local function open(name)
  return root:open_doc(core.open_doc(core.project_dir..'/'..name))
end
local function focused(view)
  local node=assert(root.root_node:get_node_for_view(view))
  assert(core.active_view==view and node.active_view==view,'opening a file did not focus its document and tab')
  local index=node:get_view_idx(view)
  assert(index>=node.tab_offset and index<node.tab_offset+node:get_visible_tabs_number(),'opened tab was not brought into view')
  return node,index
end
for i=1,3 do
  local file=assert(io.open(core.project_dir..'/tab-'..i..'.txt','w'))
  file:write('File '..i..'\n');file:close()
end
local first=open('tab-1.txt')
local node=focused(first)
assert(node.views[#node.views]==first,'new file did not open at the rightmost position')
local second=open('tab-2.txt')
local first_index=node:get_view_idx(first)
local count=#node.views
assert(open('tab-1.txt')==first,'reopening a file created another view')
focused(first)
assert(#node.views==count and node:get_view_idx(first)==first_index,'reopening a file changed tab order')
local third=open('tab-3.txt')
focused(third)
assert(node.views[#node.views]==third and node.views[#node.views-1]==second,'new tab was inserted beside the active tab')

local max_tabs=config.max_tabs
config.max_tabs=2
open('tab-3.txt');focused(third)
assert(node.tab_offset>1,'overflow did not scroll to the rightmost tab')
open('tab-1.txt');focused(first)
assert(node:get_view_idx(first)==first_index,'revealing a tab reordered it')
assert(require('plugins.litefront_media').open_text(first.doc.abs_filename)==first,'opening as text bypassed tab reuse')
focused(first)

-- Exercise the asynchronous native Open dialog result with disposable files.
local start=process.start
process.start=function(args,...)
  if args[2]~='file' then return start(args,...) end
  local read=false
  return {
    read_stdout=function() if not read then read=true;return third.doc.abs_filename end end,
    read_stderr=function() end,running=function() return false end,returncode=function() return 0 end,
  }
end
require('plugins.litefront_files').open(false)
coroutine.yield(.1)
process.start=start
focused(third)
assert(#node.views==count+1,'native Open duplicated an existing tab')

-- Reopening from another pane must select the original view.
node:split('right',require('core.docview')(core.open_doc()))
root.root_node:update_layout()
assert(core.active_view~=first,'split did not activate its new pane')
assert(open('tab-1.txt')==first,'opening from another pane duplicated the file')
focused(first)
local matches=0
for _,view in ipairs(root.root_node:get_children()) do if view.doc==first.doc then matches=matches+1 end end
assert(matches==1,'reopening across panes left duplicate tabs')
config.max_tabs=max_tabs
